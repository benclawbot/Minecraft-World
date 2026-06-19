struct UiVertex {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn ui_vs(input: UiVertex) -> UiOutput {
    var output: UiOutput;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.color = input.color;
    return output;
}

struct UiOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@fragment
fn ui_fs(input: UiOutput) -> @location(0) vec4<f32> {
    return input.color;
}
