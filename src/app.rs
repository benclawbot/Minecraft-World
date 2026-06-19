use crate::{
    block::Block,
    camera::Camera,
    chunk::ChunkPos,
    metrics::{SampleSeries, process_memory_bytes},
    quality::AdaptiveQuality,
    raycast::raycast,
    renderer::{RenderStats, Renderer},
    save::{SaveData, load_world, save_world_atomic},
    streaming::{StreamWorkerPool, prioritized_chunks},
    world::World,
};
use anyhow::Result;
use glam::Vec3;
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Fullscreen, Window, WindowId},
};

const DEFAULT_SEED: u64 = 0xFAB1_E500_5EED;

pub fn run() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "fable_voxel=info,wgpu_core=warn,wgpu_hal=warn".into()),
        )
        .init();
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::default();
    event_loop.run_app(&mut app)?;
    Ok(())
}

struct App {
    window: Option<Arc<Window>>,
    game: Option<Game>,
    benchmark_seconds: Option<u64>,
}

impl Default for App {
    fn default() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let benchmark_seconds = args
            .windows(2)
            .find(|pair| pair[0] == "--benchmark-seconds")
            .and_then(|pair| pair[1].parse().ok());
        Self {
            window: None,
            game: None,
            benchmark_seconds,
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attributes = Window::default_attributes()
            .with_title("Fable Voxel — starting")
            .with_inner_size(LogicalSize::new(1600.0, 1000.0))
            .with_min_inner_size(LogicalSize::new(960.0, 600.0));
        if self.benchmark_seconds.is_some() {
            attributes = attributes.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                tracing::error!(%error, "failed to create window");
                event_loop.exit();
                return;
            }
        };
        match pollster::block_on(Game::new(Arc::clone(&window), self.benchmark_seconds)) {
            Ok(game) => {
                tracing::info!(adapter = game.renderer.adapter_name(), "renderer ready");
                self.game = Some(game);
                self.window = Some(window);
            }
            Err(error) => {
                tracing::error!(?error, "failed to initialize game");
                event_loop.exit();
            }
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if let (Some(game), DeviceEvent::MouseMotion { delta }) = (&mut self.game, event)
            && game.mouse_captured
        {
            game.camera
                .rotate(delta.0 as f32 * 0.0021, -delta.1 as f32 * 0.0021);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let (Some(window), Some(game)) = (&self.window, &mut self.game) else {
            return;
        };
        if window.id() != window_id {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                if let Err(error) = game.save() {
                    tracing::error!(?error, "save on exit failed");
                }
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                game.renderer.resize(size);
                game.camera.aspect = size.width.max(1) as f32 / size.height.max(1) as f32;
            }
            WindowEvent::Focused(false) => game.release_cursor(window),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    if pressed {
                        game.keys.insert(code);
                    } else {
                        game.keys.remove(&code);
                    }
                    if pressed && !event.repeat {
                        match code {
                            KeyCode::Escape => game.release_cursor(window),
                            KeyCode::F5 => {
                                if let Err(error) = game.save() {
                                    tracing::error!(?error, "manual save failed");
                                }
                            }
                            KeyCode::F9 => {
                                if let Err(error) = game.load() {
                                    tracing::error!(?error, "manual load failed");
                                }
                            }
                            KeyCode::Digit1 => game.selected = 0,
                            KeyCode::Digit2 => game.selected = 1,
                            KeyCode::Digit3 => game.selected = 2,
                            KeyCode::Digit4 => game.selected = 3,
                            KeyCode::Digit5 => game.selected = 4,
                            KeyCode::Digit6 => game.selected = 5,
                            KeyCode::Digit7 => game.selected = 6,
                            KeyCode::Digit8 => game.selected = 7,
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                if !game.mouse_captured {
                    game.capture_cursor(window);
                } else if button == MouseButton::Left {
                    game.edit(false);
                } else if button == MouseButton::Right {
                    game.edit(true);
                }
            }
            WindowEvent::RedrawRequested if game.frame(window) => {
                if let Err(error) = game.save() {
                    tracing::error!(?error, "benchmark exit save failed");
                }
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {}
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

struct Game {
    renderer: Renderer,
    camera: Camera,
    world: World,
    workers: StreamWorkerPool,
    quality: AdaptiveQuality,
    keys: HashSet<KeyCode>,
    remesh_queue: HashSet<ChunkPos>,
    selected: usize,
    mouse_captured: bool,
    time_of_day: f32,
    last_frame: Instant,
    title_timer: Duration,
    smoothed_fps: f32,
    last_stats: RenderStats,
    save_path: PathBuf,
    benchmark: Option<GpuBenchmarkState>,
}

impl Game {
    async fn new(window: Arc<Window>, benchmark_seconds: Option<u64>) -> Result<Self> {
        let save_path = PathBuf::from("saves").join("world.ron");
        let loaded = load_world(&save_path).ok();
        let seed = loaded.as_ref().map_or(DEFAULT_SEED, |save| save.seed);
        let size = window.inner_size();
        let mut world = World::new(seed);
        let (camera, time_of_day, selected) = if let Some(save) = loaded {
            world.replace_overrides(save.overrides);
            (
                Camera::new(
                    Vec3::from_array(save.player_position),
                    save.yaw,
                    save.pitch,
                    size.width.max(1) as f32 / size.height.max(1) as f32,
                ),
                save.time_of_day,
                Block::PLACEABLE
                    .iter()
                    .position(|block| *block == save.selected_block)
                    .unwrap_or(0),
            )
        } else {
            let terrain_height = crate::terrain::TerrainGenerator::new(seed).height_at(8, 8);
            (
                Camera::new(
                    Vec3::new(8.0, terrain_height as f32 + 18.0, 8.0),
                    0.65,
                    -0.22,
                    size.width.max(1) as f32 / size.height.max(1) as f32,
                ),
                0.18,
                0,
            )
        };
        let renderer = Renderer::new(window).await?;
        let worker_count = std::thread::available_parallelism()
            .map_or(2, |count| count.get().saturating_sub(2).clamp(2, 4));

        Ok(Self {
            renderer,
            camera,
            world,
            workers: StreamWorkerPool::new(seed, worker_count, 256),
            quality: AdaptiveQuality::default(),
            keys: HashSet::new(),
            remesh_queue: HashSet::new(),
            selected,
            mouse_captured: false,
            time_of_day,
            last_frame: Instant::now(),
            title_timer: Duration::ZERO,
            smoothed_fps: 60.0,
            last_stats: RenderStats::default(),
            save_path,
            benchmark: benchmark_seconds.map(GpuBenchmarkState::new),
        })
    }

    fn frame(&mut self, window: &Window) -> bool {
        let now = Instant::now();
        let delta = (now - self.last_frame).min(Duration::from_millis(100));
        self.last_frame = now;
        let dt = delta.as_secs_f32();
        self.update_movement(dt);
        if self.benchmark.is_some() {
            self.camera.position += self.camera.horizontal_forward() * 8.0 * dt;
        }
        self.time_of_day = (self.time_of_day + dt / 360.0) % 1.0;
        self.update_streaming();

        let instantaneous = 1.0 / dt.max(0.000_1);
        self.smoothed_fps = self.smoothed_fps * 0.93 + instantaneous * 0.07;
        self.quality.update(self.smoothed_fps, dt);
        let torches = self.world.nearest_torches(self.camera.position, 8);
        self.last_stats = self.renderer.render(
            &self.camera,
            self.time_of_day,
            self.quality.settings(),
            &torches,
            self.selected,
        );
        let should_exit = self.benchmark.as_mut().is_some_and(|benchmark| {
            benchmark.record(
                delta,
                self.renderer.output_size(),
                self.renderer.adapter_name(),
                self.quality.degradation_step(),
                self.renderer.chunk_count(),
            )
        });

        self.title_timer += delta;
        if self.title_timer >= Duration::from_millis(500) {
            self.title_timer = Duration::ZERO;
            let block = Block::PLACEABLE[self.selected];
            window.set_title(&format!(
                "Fable Voxel | {:.0} FPS ({:.1} ms) | chunks {}/{} | {:.1}M tris | mesh {:.1} MB | q{} | {:?} | {}",
                self.smoothed_fps,
                1000.0 / self.smoothed_fps.max(1.0),
                self.last_stats.drawn_chunks,
                self.renderer.chunk_count(),
                self.last_stats.triangles as f64 / 1_000_000.0,
                self.last_stats.gpu_mesh_bytes as f64 / 1_048_576.0,
                self.quality.degradation_step(),
                block,
                self.renderer.adapter_name(),
            ));
        }
        should_exit
    }

    fn update_movement(&mut self, dt: f32) {
        let mut movement = Vec3::ZERO;
        if self.keys.contains(&KeyCode::KeyW) {
            movement += self.camera.horizontal_forward();
        }
        if self.keys.contains(&KeyCode::KeyS) {
            movement -= self.camera.horizontal_forward();
        }
        if self.keys.contains(&KeyCode::KeyD) {
            movement += self.camera.right();
        }
        if self.keys.contains(&KeyCode::KeyA) {
            movement -= self.camera.right();
        }
        if self.keys.contains(&KeyCode::Space) {
            movement += Vec3::Y;
        }
        if self.keys.contains(&KeyCode::ShiftLeft) || self.keys.contains(&KeyCode::ShiftRight) {
            movement -= Vec3::Y;
        }
        if movement.length_squared() > 0.0 {
            let sprint = if self.keys.contains(&KeyCode::ControlLeft) {
                3.0
            } else {
                1.0
            };
            self.camera.position += movement.normalize() * 18.0 * sprint * dt;
        }
    }

    fn update_streaming(&mut self) {
        let settings = self.quality.settings();
        let center = self.camera.chunk_pos();
        let forward = self.camera.horizontal_forward();
        let desired = prioritized_chunks(center, settings.render_distance, [forward.x, forward.z]);
        let mut requested = 0;
        for pos in desired {
            if self.world.chunk(pos).is_none() && self.workers.request(pos) {
                requested += 1;
                if requested >= 8 {
                    break;
                }
            }
        }

        for _ in 0..2 {
            let Some(build) = self.workers.try_recv() else {
                break;
            };
            let has_overrides = self.world.has_overrides_in_chunk(build.pos);
            self.world.insert_chunk(build.chunk);
            self.renderer.upload_chunk(build.pos, build.mesh);
            if has_overrides {
                self.remesh_queue.insert(build.pos);
            }
        }

        let queued: Vec<_> = self.remesh_queue.iter().copied().collect();
        for pos in queued.into_iter().take(2) {
            if let Some(chunk) = self.world.chunk(pos).cloned() {
                if self.workers.request_remesh(chunk) {
                    self.remesh_queue.remove(&pos);
                }
            } else {
                self.remesh_queue.remove(&pos);
            }
        }

        let eviction_radius = settings.render_distance + 2;
        let candidates: Vec<_> = self.world.take_dirty_chunks().into_iter().collect();
        self.remesh_queue.extend(candidates);

        let evict: Vec<_> = self
            .world
            .loaded_positions()
            .filter(|pos| {
                (pos.x - center.x).abs() > eviction_radius
                    || (pos.z - center.z).abs() > eviction_radius
            })
            .collect();
        for pos in evict {
            if self.world.remove_chunk(pos).is_some() {
                self.renderer.remove_chunk(pos);
                self.remesh_queue.remove(&pos);
            }
        }
    }

    fn edit(&mut self, place: bool) {
        let Some(hit) = raycast(self.camera.position, self.camera.forward(), 8.0, |pos| {
            self.world.get_block(pos)
        }) else {
            return;
        };
        let position = if place { hit.adjacent } else { hit.block };
        let block = if place {
            Block::PLACEABLE[self.selected]
        } else {
            Block::Air
        };
        self.world.set_block(position, block);
        self.remesh_queue.extend(self.world.take_dirty_chunks());
    }

    fn capture_cursor(&mut self, window: &Window) {
        let captured = window
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
            .is_ok();
        window.set_cursor_visible(!captured);
        self.mouse_captured = captured;
    }

    fn release_cursor(&mut self, window: &Window) {
        let _ = window.set_cursor_grab(CursorGrabMode::None);
        window.set_cursor_visible(true);
        self.mouse_captured = false;
        self.keys.clear();
    }

    fn save(&self) -> Result<()> {
        let mut data = SaveData::new(self.world.seed());
        data.player_position = self.camera.position.to_array();
        data.yaw = self.camera.yaw;
        data.pitch = self.camera.pitch;
        data.time_of_day = self.time_of_day;
        data.selected_block = Block::PLACEABLE[self.selected];
        data.overrides = self.world.overrides().clone();
        save_world_atomic(&self.save_path, &data)
    }

    fn load(&mut self) -> Result<()> {
        let data = load_world(&self.save_path)?;
        anyhow::ensure!(
            data.seed == self.world.seed(),
            "save seed {} does not match active world seed {}",
            data.seed,
            self.world.seed()
        );
        for pos in self.world.clear_chunks() {
            self.renderer.remove_chunk(pos);
        }
        self.camera.position = Vec3::from_array(data.player_position);
        self.camera.yaw = data.yaw;
        self.camera.pitch = data.pitch;
        self.time_of_day = data.time_of_day;
        self.selected = Block::PLACEABLE
            .iter()
            .position(|block| *block == data.selected_block)
            .unwrap_or(0);
        self.world.replace_overrides(data.overrides);
        self.remesh_queue.extend(self.world.take_dirty_chunks());
        Ok(())
    }
}

struct GpuBenchmarkState {
    started: Instant,
    warmup: Duration,
    sample_duration: Duration,
    frame_ms: SampleSeries,
    sampled_frames: u64,
    peak_memory_bytes: u64,
    wrote_report: bool,
}

#[derive(Serialize)]
struct GpuBenchmarkReport {
    format_version: u32,
    adapter: String,
    width: u32,
    height: u32,
    sample_seconds: f64,
    sampled_frames: u64,
    average_fps: f64,
    frame_ms: crate::metrics::SampleSummary,
    peak_memory_bytes: u64,
    final_quality_step: u8,
    loaded_chunks: usize,
    passed_40_fps_gate: bool,
}

impl GpuBenchmarkState {
    fn new(sample_seconds: u64) -> Self {
        Self {
            started: Instant::now(),
            warmup: Duration::from_secs(5),
            sample_duration: Duration::from_secs(sample_seconds.max(5)),
            frame_ms: SampleSeries::default(),
            sampled_frames: 0,
            peak_memory_bytes: process_memory_bytes(),
            wrote_report: false,
        }
    }

    fn record(
        &mut self,
        frame_time: Duration,
        size: winit::dpi::PhysicalSize<u32>,
        adapter: &str,
        quality_step: u8,
        loaded_chunks: usize,
    ) -> bool {
        let elapsed = self.started.elapsed();
        if elapsed >= self.warmup {
            self.frame_ms.push(frame_time.as_secs_f64() * 1000.0);
            self.sampled_frames += 1;
            if self.sampled_frames.is_multiple_of(60) {
                self.peak_memory_bytes = self.peak_memory_bytes.max(process_memory_bytes());
            }
        }
        if elapsed < self.warmup + self.sample_duration || self.wrote_report {
            return false;
        }
        self.wrote_report = true;
        self.peak_memory_bytes = self.peak_memory_bytes.max(process_memory_bytes());
        let summary = self.frame_ms.summary();
        let average_fps = if summary.average > 0.0 {
            1000.0 / summary.average
        } else {
            0.0
        };
        let report = GpuBenchmarkReport {
            format_version: 1,
            adapter: adapter.to_owned(),
            width: size.width,
            height: size.height,
            sample_seconds: self.sample_duration.as_secs_f64(),
            sampled_frames: self.sampled_frames,
            average_fps,
            frame_ms: summary,
            peak_memory_bytes: self.peak_memory_bytes,
            final_quality_step: quality_step,
            loaded_chunks,
            passed_40_fps_gate: average_fps >= 40.0
                && summary.p99 <= 25.0
                && self.peak_memory_bytes < 4 * 1024 * 1024 * 1024,
        };
        if let Err(error) = fs::create_dir_all("reports").and_then(|_| {
            let bytes = serde_json::to_vec_pretty(&report).map_err(std::io::Error::other)?;
            fs::write("reports/gpu-benchmark.json", bytes)
        }) {
            tracing::error!(%error, "failed to write GPU benchmark report");
        }
        true
    }
}
