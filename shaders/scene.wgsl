struct Scene {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    shadow_view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    sun_direction: vec4<f32>,
    sun_color: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    fog_color: vec4<f32>,
    params: vec4<f32>,
    torch_positions: array<vec4<f32>, 8>,
    torch_meta: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) material: u32,
    @location(4) flags: u32,
};

struct WorldVertex {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) material: u32,
    @location(4) @interpolate(flat) flags: u32,
    @location(5) shadow_position: vec4<f32>,
};

fn animated_position(input: VertexInput, water: bool) -> vec3<f32> {
    var position = input.position;
    let time = scene.params.x;
    if (water) {
        position.y += sin(position.x * 0.19 + time * 1.2) * 0.10;
        position.y += sin(position.z * 0.14 - time * 0.9) * 0.07;
    } else if ((input.flags & 1u) != 0u) {
        let sway = sin(position.x * 0.17 + position.z * 0.11 + time * 1.8);
        let secondary = sin(position.z * 0.23 - time * 1.2);
        let amount = scene.params.y * (0.035 + 0.035 * max(input.normal.y, 0.0));
        position.x += (sway + secondary * 0.35) * amount;
        position.z += secondary * amount * 0.55;
    }
    return position;
}

@vertex
fn terrain_vs(input: VertexInput) -> WorldVertex {
    let position = animated_position(input, false);
    var output: WorldVertex;
    output.clip_position = scene.view_proj * vec4<f32>(position, 1.0);
    output.world_position = position;
    output.normal = input.normal;
    output.uv = input.uv;
    output.material = input.material;
    output.flags = input.flags;
    output.shadow_position = scene.shadow_view_proj * vec4<f32>(position, 1.0);
    return output;
}

@vertex
fn water_vs(input: VertexInput) -> WorldVertex {
    let position = animated_position(input, true);
    var output: WorldVertex;
    output.clip_position = scene.view_proj * vec4<f32>(position, 1.0);
    output.world_position = position;
    output.normal = input.normal;
    output.uv = input.uv;
    output.material = input.material;
    output.flags = input.flags;
    output.shadow_position = scene.shadow_view_proj * vec4<f32>(position, 1.0);
    return output;
}

@vertex
fn shadow_vs(input: VertexInput) -> @builtin(position) vec4<f32> {
    let position = animated_position(input, false);
    return scene.shadow_view_proj * vec4<f32>(position, 1.0);
}

fn palette(material: u32, normal: vec3<f32>, flags: u32) -> vec3<f32> {
    switch material {
        case 1u: { return vec3<f32>(0.42, 0.44, 0.47); }
        case 2u: { return vec3<f32>(0.42, 0.29, 0.18); }
        case 3u: {
            if ((flags & 4u) != 0u) { return vec3<f32>(0.31, 0.58, 0.22); }
            return vec3<f32>(0.38, 0.42, 0.18);
        }
        case 4u: { return vec3<f32>(0.78, 0.68, 0.43); }
        case 5u: { return vec3<f32>(0.86, 0.91, 0.95); }
        case 7u: {
            if (abs(normal.y) > 0.5) { return vec3<f32>(0.46, 0.31, 0.15); }
            return vec3<f32>(0.35, 0.22, 0.10);
        }
        case 8u: { return vec3<f32>(0.20, 0.48, 0.19); }
        case 9u: { return vec3<f32>(1.0, 0.54, 0.12); }
        default: { return vec3<f32>(0.72, 0.20, 0.70); }
    }
}

fn shadow_factor(shadow_position: vec4<f32>) -> f32 {
    let projected = shadow_position.xyz / shadow_position.w;
    let uv = vec2<f32>(projected.x * 0.5 + 0.5, projected.y * -0.5 + 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 ||
        projected.z <= 0.0 || projected.z >= 1.0) {
        return 1.0;
    }
    return textureSampleCompare(shadow_map, shadow_sampler, uv, projected.z - 0.0018);
}

@fragment
fn terrain_fs(input: WorldVertex) -> @location(0) vec4<f32> {
    let base = palette(input.material, input.normal, input.flags);
    let diffuse = max(dot(normalize(input.normal), normalize(scene.sun_direction.xyz)), 0.0);
    let shadow = shadow_factor(input.shadow_position);
    let ambient = 0.34 + 0.18 * max(input.normal.y, 0.0);
    let emissive = select(0.0, 1.25, (input.flags & 2u) != 0u);
    var torch_light = vec3<f32>(0.0);
    for (var index = 0u; index < 8u; index += 1u) {
        if (f32(index) < scene.torch_meta.x) {
            let delta = scene.torch_positions[index].xyz - input.world_position;
            let distance_to_torch = length(delta);
            let attenuation = pow(max(0.0, 1.0 - distance_to_torch / 11.0), 2.0);
            torch_light += vec3<f32>(1.0, 0.34, 0.07) * attenuation * 1.8;
        }
    }
    var color = base * (ambient + diffuse * shadow * scene.sun_color.rgb * 0.78) +
        vec3<f32>(1.0, 0.34, 0.06) * emissive + base * torch_light;
    color = pow(color, vec3<f32>(0.92));
    let distance = length(input.world_position - scene.camera_position.xyz);
    let fog = smoothstep(scene.params.w * 0.52, scene.params.w, distance);
    color = mix(color, scene.fog_color.rgb, fog);
    return vec4<f32>(color, 1.0);
}

@fragment
fn water_fs(input: WorldVertex) -> @location(0) vec4<f32> {
    let view_direction = normalize(scene.camera_position.xyz - input.world_position);
    let wave_normal = normalize(vec3<f32>(
        sin(input.world_position.x * 0.20 + scene.params.x) * 0.16,
        1.0,
        cos(input.world_position.z * 0.17 - scene.params.x * 0.8) * 0.16
    ));
    let fresnel = pow(1.0 - max(dot(view_direction, wave_normal), 0.0), 3.0);
    let reflected = mix(scene.sky_horizon.rgb, scene.sky_zenith.rgb, 0.42 + fresnel * 0.45);
    let shore = select(0.0, 0.24, abs(input.normal.y) < 0.5);
    var color = mix(vec3<f32>(0.035, 0.27, 0.34), reflected, 0.38 + fresnel * 0.42);
    color += vec3<f32>(0.16, 0.28, 0.22) * shore;
    let distance = length(input.world_position - scene.camera_position.xyz);
    color = mix(color, scene.fog_color.rgb, smoothstep(scene.params.w * 0.6, scene.params.w, distance));
    return vec4<f32>(color, 0.72);
}

struct SkyVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn sky_vs(@builtin(vertex_index) index: u32) -> SkyVertex {
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0)
    );
    var output: SkyVertex;
    output.position = vec4<f32>(positions[index], 0.9999, 1.0);
    output.ndc = positions[index];
    return output;
}

fn hash2(point: vec2<f32>) -> f32 {
    return fract(sin(dot(point, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn value_noise(point: vec2<f32>) -> f32 {
    let cell = floor(point);
    let local = fract(point);
    let blend_weight = local * local * (3.0 - 2.0 * local);
    return mix(
        mix(hash2(cell), hash2(cell + vec2<f32>(1.0, 0.0)), blend_weight.x),
        mix(hash2(cell + vec2<f32>(0.0, 1.0)), hash2(cell + vec2<f32>(1.0, 1.0)), blend_weight.x),
        blend_weight.y
    );
}

@fragment
fn sky_fs(input: SkyVertex) -> @location(0) vec4<f32> {
    let world = scene.inv_view_proj * vec4<f32>(input.ndc, 1.0, 1.0);
    let ray = normalize(world.xyz / world.w - scene.camera_position.xyz);
    let horizon = pow(clamp(1.0 - max(ray.y, 0.0), 0.0, 1.0), 2.2);
    var color = mix(scene.sky_zenith.rgb, scene.sky_horizon.rgb, horizon);

    let sun_dot = dot(ray, normalize(scene.sun_direction.xyz));
    let moon_dot = dot(ray, -normalize(scene.sun_direction.xyz));
    color += scene.sun_color.rgb * smoothstep(0.9988, 0.9998, sun_dot) * 1.8;
    color += vec3<f32>(0.56, 0.64, 0.82) * smoothstep(0.9991, 0.99975, moon_dot);

    if (ray.y > 0.035 && scene.params.z > 0.02) {
        let cloud_height = 170.0 + value_noise(ray.xz * 7.0) * 24.0;
        let travel = (cloud_height - scene.camera_position.y) / ray.y;
        let cloud_point = scene.camera_position.xz + ray.xz * travel +
            vec2<f32>(scene.params.x * 3.2, scene.params.x * 0.8);
        let first = value_noise(cloud_point * 0.012);
        let second = value_noise(cloud_point * 0.027 + vec2<f32>(17.0, 9.0));
        let cloud = smoothstep(0.57, 0.72, first * 0.72 + second * 0.28) * scene.params.z;
        let cloud_light = mix(vec3<f32>(0.48, 0.51, 0.58), scene.sun_color.rgb, 0.62);
        color = mix(color, cloud_light, cloud * smoothstep(0.035, 0.18, ray.y));
    }

    let horizon_band = 1.0 - smoothstep(0.0, 0.055, abs(ray.y));
    let azimuth = atan2(ray.z, ray.x);
    let mountain_height = 0.022 + 0.018 * sin(azimuth * 7.0) +
        0.010 * sin(azimuth * 17.0 + 1.7);
    let silhouette = horizon_band * select(0.0, 1.0, ray.y < mountain_height && ray.y > -0.02);
    color = mix(color, scene.fog_color.rgb * 0.43, silhouette * 0.72);
    return vec4<f32>(color, 1.0);
}
