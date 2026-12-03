#version 300 es

in vec2 position;
out vec2 uv;

void main() {
    uv = position;
    gl_Position = vec4(position.x * 2.0 - 1.0, 1.0 - position.y * 2.0, 0.0, 1.0);
}
