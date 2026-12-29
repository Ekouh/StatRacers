// The Trading Card as a solid object: two printed faces and a thin, dark edge, drawn with WebGL.
import { shade } from "../core/colour.js";
import { BOX, CORNERS, H, W } from "./trading.js";

const EYE = 2400, THICK = 9;

const VERTEX = `#version 300 es
in vec3 at; in vec4 paint; uniform vec2 turn, half_size; uniform float k; out vec4 colour; out vec2 spot;
void main() {
  float x1 = at.x * cos(turn.x) + at.z * sin(turn.x), z1 = -at.x * sin(turn.x) + at.z * cos(turn.x);
  float y2 = at.y * cos(turn.y) - z1 * sin(turn.y), z2 = at.y * sin(turn.y) + z1 * cos(turn.y);
  float w = (${EYE}.0 + z2) / ${EYE}.0;
  gl_Position = vec4(x1 * k / half_size.x, -y2 * k / half_size.y, z2 / 2000.0 * w, w);
  colour = paint; spot = paint.xy;
}`;
// paint.w is 1 for the edge (a colour) and 0 for the faces (a place in the picture)
const FRAGMENT = `#version 300 es
precision highp float;
in vec4 colour; in vec2 spot; uniform sampler2D face; uniform vec2 turn; out vec4 result;
void main() {
  if (colour.a > 0.5) { result = vec4(colour.rgb, 1.0); return; }
  vec3 c = texture(face, spot).rgb;
  // a soft reflection that wanders over the print as the card turns; none when it faces you
  float tilt = sin(turn.x), band = abs(spot.x * 0.8 + spot.y * 0.35 - 0.575 - tilt * 1.1 - turn.y * 0.6);
  c += smoothstep(0.34, 0.0, band) * 0.10 * smoothstep(0.0, 0.35, length(vec2(tilt, turn.y)));
  result = vec4(min(c, 1.0), 1.0);
}`;

const CORNER = [[-W / 2, -H / 2], [W / 2, -H / 2], [W / 2, H / 2], [-W / 2, H / 2]];

/** Where a point of the card lands, in card units from the middle. */
function project([x, y, z], yaw, pitch) {
  const x1 = x * Math.cos(yaw) + z * Math.sin(yaw), z1 = -x * Math.sin(yaw) + z * Math.cos(yaw);
  const y2 = y * Math.cos(pitch) - z1 * Math.sin(pitch), z2 = y * Math.sin(pitch) + z1 * Math.cos(pitch), k = EYE / (EYE + z2);
  return [x1 * k, y2 * k];
}

/** The scale at which the turned card keeps `height` when flat, but never leaves w x h. The near edge looks bigger, so it may step back. */
function scaleFor(yaw, pitch, height, w, h) {
  const k = height / H;
  let over = 1;
  for (const [x, y] of CORNER) for (const z of [-THICK, THICK]) { const [a, b] = project([x, y, z], yaw, pitch); over = Math.max(over, (Math.abs(a) * k) / (w / 2), (Math.abs(b) * k) / (h / 2)); }
  return k / over;
}

export class Scene {
  constructor(canvas) {
    this.canvas = canvas;
    const gl = this.gl = canvas.getContext("webgl2", { alpha: true, antialias: true, premultipliedAlpha: true, preserveDrawingBuffer: true });
    if (!gl) throw new Error("This PC cannot show the card in 3D.");
    canvas.addEventListener("webglcontextlost", (e) => { e.preventDefault(); this.lost = true; });
    canvas.addEventListener("webglcontextrestored", () => { this.lost = false; this.#build(); this.restored?.(); });
    this.#build();
  }

  #build() {
    const { gl } = this, program = gl.createProgram();
    for (const [type, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const s = gl.createShader(type);
      gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(program, s);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error("This PC cannot show the card in 3D.");
    gl.useProgram(program);
    this.at = Object.fromEntries(["turn", "half_size", "k"].map((n) => [n, gl.getUniformLocation(program, n)]));

    const data = [], quad = (p, paint) => { for (const i of [0, 1, 2, 0, 2, 3]) data.push(...p[i], ...paint[i]); };
    const uv = [[0, 0, 0, 0], [1, 0, 0, 0], [1, 1, 0, 0], [0, 1, 0, 0]];
    quad(CORNER.map(([x, y]) => [x, y, -THICK]), uv);
    quad(CORNER.map(([x, y]) => [-x, y, THICK]), uv);
    // each corner of the edge catches the light like the printed border; seen from behind, left and right change places
    for (const back of [false, true]) for (let i = 0; i < 4; i++) {
      const j = (i + 1) % 4, tone = (n) => { const c = shade(BOX, -0.12 + CORNERS[back ? [1, 0, 3, 2][n] : n] * 0.6); return [c[0] / 255, c[1] / 255, c[2] / 255, 1]; };
      quad([[...CORNER[i], -THICK], [...CORNER[j], -THICK], [...CORNER[j], THICK], [...CORNER[i], THICK]], [tone(i), tone(j), tone(j), tone(i)]);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(data), gl.STATIC_DRAW);
    for (const [name, size, from] of [["at", 3, 0], ["paint", 4, 12]]) {
      const a = gl.getAttribLocation(program, name);
      gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, size, gl.FLOAT, false, 28, from);
    }
    const sharp = gl.getExtension("EXT_texture_filter_anisotropic");
    this.faces = [0, 1].map(() => {
      const t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
      if (sharp) gl.texParameteri(gl.TEXTURE_2D, sharp.TEXTURE_MAX_ANISOTROPY_EXT, 8);
      return t;
    });
    gl.enable(gl.DEPTH_TEST);
    gl.clearColor(0, 0, 0, 0);
  }

  /** Prints a side: 0 is the front, 1 the back. */
  print(side, sheet) {
    const { gl } = this;
    if (this.lost) return;
    gl.bindTexture(gl.TEXTURE_2D, this.faces[side]);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, sheet);
    gl.generateMipmap(gl.TEXTURE_2D);
  }

  /** `height` is the card's height in canvas pixels when it faces the viewer; `room` is the space it may fill. */
  draw(yaw, pitch, height, room = [this.canvas.width, this.canvas.height]) {
    const { gl, canvas } = this, back = Math.cos(yaw) < 0;
    if (this.lost) return;
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.uniform2f(this.at.turn, yaw, pitch);
    gl.uniform2f(this.at.half_size, canvas.width / 2, canvas.height / 2);
    gl.uniform1f(this.at.k, scaleFor(yaw, pitch, height, ...room));
    gl.bindTexture(gl.TEXTURE_2D, this.faces[back ? 1 : 0]);
    gl.drawArrays(gl.TRIANGLES, back ? 6 : 0, 6);
    gl.drawArrays(gl.TRIANGLES, back ? 36 : 12, 24);
  }

  end() { this.gl.getExtension("WEBGL_lose_context")?.loseContext(); }
}
