// The living ink. One WebGL2 shader draws everything black and wet on the page:
// a distance field is marched first at 1/6 size (to skip empty space and get the
// soft shadow), then at full size only where there is ink.

const FIELD = `
precision highp float;
uniform vec2  uRes;
uniform float uAsp, uTime, uCell;
uniform vec3  uCam;            // camera; the picture plane is z = 0, y from -1 to 1
uniform vec2  uC;              // centre of the body
uniform float uS;              // its size
uniform vec2  uRot;            // turn around y and x
uniform vec2  uStretch;        // liquid stretch
uniform int   uA, uB;          // the two shapes of a change
uniform float uM;              // how far the change is
uniform vec2  uPanel;          // half size of the open notch
uniform vec3  uNeck;           // radius, half width, top radius
uniform float uNeckY;          // where the neck meets the body
uniform vec3  uTop;            // ceiling y, width and depth of the sag
uniform vec4  uTrio;           // amount, offset, half width, half height of the side pieces
uniform float uTrioY;
uniform float uPool;           // the ink that rises from below
uniform vec3  uDrip;           // x of the two drips, amount
uniform float uWob, uSeep, uCut, uShort;
uniform float uSpin;
uniform vec4  uE1, uE2;        // eyes, in world units: centre and radius

const float ZN = .55, ZF = -.62;

float smin(float a, float b, float k){ float h = max(k - abs(a - b), 0.) / k; return min(a, b) - h*h*k*.25; }
float smax(float a, float b, float k){ return -smin(-a, -b, k); }
mat2 rot(float a){ float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
float ell(vec3 p, vec3 r){ float a = length(p/r), b = length(p/(r*r)); return a*(a - 1.)/max(b, 1e-4); }
float cap(vec3 p, vec3 a, vec3 b, float r){ vec3 q = p - a, d = b - a; return length(q - d*clamp(dot(q, d)/dot(d, d), 0., 1.)) - r; }
float rrect(vec2 p, vec2 b, float r){ vec2 q = abs(p) - b + r; return min(max(q.x, q.y), 0.) + length(max(q, 0.)) - r; }
float extr(float d, float z, float h, float r){ vec2 w = vec2(d + r, abs(z) - h + r); return min(max(w.x, w.y), 0.) + length(max(w, 0.)) - r; }

float panel(vec3 p, vec2 b){
  float d = extr(rrect(p.xy, b, .13), p.z, .085, .05);
  float cut = extr(rrect(p.xy, b - .045, .095), p.z - .12 - (1. - uCut)*.12, .07, .02);
  return smax(d, -cut, .03);
}
float shape(int k, vec3 p){
  if (k == 0) return ell(p - vec3(0., -.01, 0.), vec3(.42, .45, .40));
  if (k == 1) {
    vec3 a = p - vec3(-.30, -.36, 0.), b = p - vec3(.26, -.30, 0.);
    a.xy = rot(-.35)*a.xy; b.xy = rot(-.35)*b.xy;
    float d = min(ell(a, vec3(.185, .135, .13)), ell(b, vec3(.185, .135, .13)));
    d = smin(d, min(cap(p, vec3(-.145, -.33, 0.), vec3(-.145, .36, 0.), .034), cap(p, vec3(.415, -.27, 0.), vec3(.415, .43, 0.), .034)), .05);
    vec3 q = p - vec3(.135, .37, 0.); q.y -= q.x*.125;
    return smin(d, extr(rrect(q.xy, vec2(.315, .075), .03), q.z, .055, .025), .04);
  }
  if (k == 2) return length(p) - .46;
  if (k == 3) {
    float d = smax(length(p.xy) - .48, .40 - length(p.xy - vec2(.21, .13)), .05);
    return extr(d, p.z, .13, .075);
  }
  if (k == 4) return extr(rrect(p.xy, vec2(.27, .50), .085), p.z, .06, .03);
  return panel(p, uPanel);
}
float neck(vec3 p, float x, float y0, float r, float w, float rt, float pinch){
  if (r < .002) return 9.;
  float y1 = uTop.x + .1, h = clamp((p.y - y0)/max(y1 - y0, .01), 0., 1.);
  float rr = mix(r, rt, h*h) * (1. - pinch*16.*h*h*(1. - h)*(1. - h));
  vec3 q = vec3(max(abs(p.x - x) - w, 0.), p.y - mix(y0, y1, h), p.z);
  return length(q) - rr;
}
float drop(vec3 p, float x, float y, float len, float r, float t){
  float e = max(0., t - .55)/.45;
  float l = len*(.75 + .35*sin(min(t, .55)*2.85));
  float d = smin(cap(p, vec3(x, y + .1, 0.), vec3(x, y - l, 0.), r*.5), length(p - vec3(x, y - l, 0.)) - r, r*1.6);
  return min(d, length((p - vec3(x, y - l - mix(2.2, .5, uShort)*e*e, 0.))*vec3(1., .86, 1.)) - r*.72*smoothstep(0., .12, e)*(1. - uShort*e));
}
float body(vec3 p){
  vec3 l = p - vec3(uC, 0.);
  l.xy *= uStretch; l /= uS;
  l.xz = rot(uRot.x)*l.xz; l.yz = rot(uRot.y)*l.yz;
  float d;
  if (uM < .002) d = shape(uA, l);
  else if (uM > .998) d = shape(uB, l);
  else {
    float b = 4.*uM*(1. - uM);
    d = mix(shape(uA, l), shape(uB, l), smoothstep(0., 1., uM));
    d = smin(d, length(l) - .30*b, .28*b + .001);
  }
  return d*uS;
}
float field(vec3 p){
  float d = ell(p - vec3(uC.x*.9, uTop.x + .06, 0.), vec3(uTop.y, uTop.z, .30));
  d = min(d, extr(uTop.x + (abs(uTop.x - 1.) < 1e-5 ? .6 : .02) - p.y, p.z, .30, .12));
  d = smin(d, neck(p, uC.x, uNeckY, uNeck.x, uNeck.y, uNeck.z, .34*step(uNeck.y, .02)), .24);
  float b = body(p);
  if (uTrio.x > .01) {
    vec3 q = vec3(abs(p.x - uC.x) - uTrio.y, p.y - uTrioY, p.z);
    b = min(b, panel(q, uTrio.zw));
    d = smin(d, neck(vec3(q.x, p.yz), 0., uTrioY + uTrio.w - .02, .05*uTrio.x, uTrio.z*.45, .07, 0.), .16);
  }
  d = smin(d, b, .11 + .08*float(uA == 0 && uB == 0));
  if (uDrip.z > .01) {
    d = smin(d, drop(p, uDrip.x, uTop.x - uTop.z*.25, .20*uDrip.z, .045*uDrip.z, fract(uTime*.11)), .10);
    d = smin(d, drop(p, uDrip.y, uTop.x - uTop.z*.10, .15*uDrip.z, .052*uDrip.z, fract(uTime*.083 + .4)), .10);
  }
  if (uSeep > .01) {
    d = smin(d, drop(p, uC.x - uPanel.x*.56, uC.y - uPanel.y + .05, .17*uSeep, .034*uSeep, fract(uTime*.09 + .2)), .09);
    d = smin(d, drop(p, uC.x + uPanel.x*.52, uC.y - uPanel.y + .05, .23*uSeep, .042*uSeep, fract(uTime*.071 + .65)), .09);
  }
  if (uPool > -1.25) {
    float w = .014*sin(p.x*5. + uTime*1.3) + .010*sin(p.x*9.7 - uTime*1.7);
    d = smin(d, extr(p.y - uPool - w, p.z + .05, .36, .14), .26);
  }
  if (uWob > .01) d += uWob*.022*sin(p.x*8. + uTime*6.)*sin(p.y*7. - uTime*5.)*cos(p.z*6.);
  return d;
}
float eye(vec3 p, vec4 e){ return e.w < .004 ? 9. : ell(p - e.xyz, e.w*vec3(1., 1.04, .62)); }
float eyes(vec3 p){ return min(eye(p, uE1), eye(p, uE2)); }
float map(vec3 p){ return min(field(p), eyes(p)); }
vec3 ray(vec2 px){ vec2 q = (px/uRes*2. - 1.)*vec2(uAsp, 1.); return normalize(vec3(q, 0.) - uCam); }
`;

const PRE = `#version 300 es
${FIELD}
out vec4 o;
void main(){
  vec2 px = gl_FragCoord.xy*uCell;
  vec3 rd = ray(px);
  float t0 = (uCam.z - ZN)/-rd.z, t1 = (uCam.z - ZF)/-rd.z, t = t0;
  float cone = uCell*1.5/uRes.y;
  float hit = 0.;
  for (int i = 0; i < 40; i++) {
    float d = map(uCam + rd*t);
    if (d < cone*1.15) { hit = 1.; break; }
    t += (d - cone*.6)*.9;
    if (t > t1) break;
  }
  // soft shadow on the wall, light from the upper left
  vec3 w = uCam + rd*t1, L = normalize(vec3(-.42, .62, .9));
  float s = 1., k = .08;
  for (int i = 0; i < 24; i++) { s = min(s, .5 + .5*field(w + L*k)/(.12 + k*.46)); k += .049; }
  s = clamp(s, 0., 1.);
  o = vec4(hit > .5 ? t - t0 : 9., s*s*(3. - 2.*s), 0., 1.);
}`;

const MAIN = `#version 300 es
${FIELD}
uniform sampler2D uPre;
uniform vec3 uWallA, uWallB, uInk;
uniform vec3 uL1, uL2;         // where each eye looks
uniform float uLid, uFace, uBall, uStars, uOut;
out vec4 o;

float box(vec2 p, vec2 c, vec2 b, float s){ vec2 q = abs(p - c) - b; return smoothstep(s, -s, max(q.x, q.y)); }
vec3 room(vec3 r){
  vec3 wall = mix(uWallB, uWallA, .5 + .5*r.y);
  vec3 c = mix(vec3(.004, .010, .008), wall*.95, smoothstep(.25, -.55, r.z));
  vec2 q = r.xy/(1.05 + r.z);
  q = mat2(.96, -.28, .28, .96)*q;
  float a = box(q, vec2(-.50, .62), vec2(.17, .20), .012);
  a *= 1. - box(q, vec2(-.50, .62), vec2(.012, .3), .006);
  float b = box(q, vec2(.66, .22), vec2(.035, .42), .012);
  float c2 = box(q, vec2(.1, -.86), vec2(.34, .035), .03);
  return c + vec3(1., .99, .96)*(a*26. + b*17.) + wall*c2*3.;
}
vec3 nrm(vec3 p){
  // in a loop on purpose: Windows compiles it several times faster this way
  vec3 n = vec3(0.);
  for (int i = min(0, uA); i < 4; i++) {
    vec3 e = 2.*vec3(float(((i + 3) >> 1) & 1), float((i >> 1) & 1), float(i & 1)) - 1.;
    n += e*map(p + e*.0013);
  }
  return normalize(n);
}
vec3 wallAt(vec2 w, float s){
  vec2 u = vec2(w.x/uAsp, w.y);
  vec3 c = mix(uWallB, uWallA, smoothstep(-1.15, .95, u.y - u.x*.38));
  c *= 1. + .07*exp(-3.*dot(u - vec2(-.35, .25), u - vec2(-.35, .25)));
  if (uStars > .01) {
    vec2 g = w*9., i = floor(g), f = fract(g) - .5;
    float h = fract(sin(dot(i, vec2(127.1, 311.7)))*43758.5);
    vec2 off = vec2(fract(h*17.), fract(h*43.))*.6 - .3;
    c += uStars*step(.80, h)*smoothstep(.075*fract(h*91.) + .012, 0., length(f - off))*(.6 + .4*sin(uTime*1.4 + h*40.))*smoothstep(-.5, .5, w.y)*vec3(1., .93, .78);
  }
  return c*mix(vec3(.50, .60, .60), vec3(1.), s);
}
// patches of a football: nearest pentagon or hexagon centre of a truncated icosahedron
vec2 football(vec3 n){
  const float g = 1.618034; vec3 a = abs(n);
  float p5 = max(max(dot(a, vec3(0., 1., g)), dot(a, vec3(1., g, 0.))), dot(a, vec3(g, 0., 1.)))/1.902113;
  const float ig = .618034;
  float h1 = (a.x + a.y + a.z)/1.7320508;
  float h2 = max(max(dot(a, vec3(0., g, ig)), dot(a, vec3(g, ig, 0.))), dot(a, vec3(ig, 0., g)))/1.7320508;
  float p6 = max(h1, h2);
  return vec2(p5*1.0 - p6*.985, p5);
}
vec3 photo(vec2 p){
  vec3 c = mix(vec3(.28, .09, .48), vec3(.06, .04, .22), smoothstep(-.1, .45, p.y));
  c = mix(c, vec3(.95, .62, .30), smoothstep(.006, -.006, length(p - vec2(0., .06)) - .115)*step(-.02, p.y));
  float m = min(abs(p.x + .17)*.75 - .03, abs(p.x - .17)*.75 - .05);
  c = mix(c, vec3(.05, .025, .13), smoothstep(.004, -.004, p.y + m - .02));
  float r = mix(.012, .075, clamp(-(p.y + .1)/.3, 0., 1.));
  return mix(c, vec3(.95, .68, .40), step(p.y, -.1)*smoothstep(.004, -.004, abs(p.x) - r));
}
vec3 shade(vec3 p, vec3 rd){
  vec3 n = nrm(p), v = -rd;
  float e1 = eye(p, uE1), e2 = eye(p, uE2), f = field(p);
  float fr = pow(1. - clamp(dot(n, v), 0., 1.), 5.);
  vec3 env = room(reflect(rd, n));
  if (min(e1, e2) < f) {
    bool one = e1 < e2;
    vec4 e = one ? uE1 : uE2; vec3 look = one ? uL1 : uL2;
    vec3 m = normalize((p - e.xyz)/vec3(1., 1.04, .62));
    float aa = .02 + .0015/e.w;
    vec3 c = mix(vec3(.55, .74, .67), vec3(.95, .985, .96), smoothstep(-.9, .7, n.y + n.z*.5));
    float d = dot(m, look);
    c = mix(c, vec3(.006, .012, .011), smoothstep(.845 - aa, .845 + aa, d));
    vec3 gl = normalize(look + vec3(-.22, .26, .1));
    c = mix(c, vec3(1.), smoothstep(.985 - aa*.3, .985 + aa*.3, dot(m, gl)));
    float lid = smoothstep(-.03, .03, m.y - mix(1.1, -1.1, uLid));
    vec3 ink = uInk + env*(.045 + fr);
    c = c*(.9 + .1*n.z) + env*(.018 + .25*fr);
    c *= smoothstep(0., .02 + e.w*.16, f + .012)*.45 + .55;
    return mix(c, ink, lid);
  }
  float ao = clamp(.45 + 4.5*field(p + n*.12), 0., 1.), rim = mix(.35, 1., smoothstep(0., .055*uS + .01, min(e1, e2)));
  vec3 col = uInk + env*(.045 + .95*fr)*mix(.55, 1., ao);
  col += mix(uWallB, uWallA, .5)*.11*pow(1. - clamp(dot(n, v), 0., 1.), 2.)*ao;
  if (uBall > .01 || uFace > .01) {
    vec3 l = p - vec3(uC, 0.); l.xy *= uStretch; l /= uS; l.xz = rot(uRot.x)*l.xz; l.yz = rot(uRot.y)*l.yz;
    if (uBall > .01 && length(l) < .475) {
      vec3 q = normalize(l); q.xz = rot(uSpin)*q.xz; q.xy = rot(.5)*q.xy;
      vec2 b = football(q);
      float w = .004;
      vec3 white = vec3(.90, .96, .93)*(.52 + .48*clamp(dot(n, normalize(vec3(-.4, .7, .6))), 0., 1.)) + env*(.02 + .35*fr);
      col = mix(col, white*rim, smoothstep(-w, w, b.x)*uBall);
    }
    if (uFace > .01 && l.z > .045) {
      vec2 q = l.xy - vec2(0., -.13);
      float m = smoothstep(.006, -.006, rrect(q, vec2(.215, .30), .05))*uFace;
      col = mix(col, photo(q) + env*.03, m);
    }
  }
  return col;
}
void main(){
  vec3 rd = ray(gl_FragCoord.xy);
  float t0 = (uCam.z - ZN)/-rd.z, t1 = (uCam.z - ZF)/-rd.z;
  ivec2 cell = ivec2(gl_FragCoord.xy/uCell);
  float st = texelFetch(uPre, cell, 0).x;
  vec3 wp = uCam + rd*t1;
  float sh = texture(uPre, gl_FragCoord.xy/uCell/vec2(textureSize(uPre, 0))).y;
  vec3 col = wallAt(wp.xy, sh);
  if (st < 8.) {
    float t = t0 + max(st - .004, 0.), px = 2.2/uRes.y, best = 9., bt = t;
    bool hit = false;
    for (int i = 0; i < 56; i++) {
      float d = map(uCam + rd*t);
      if (d < best) { best = d; bt = t; }
      if (d < .0007) { hit = true; break; }
      t += d*.88;
      if (t > t1) break;
    }
    if (hit || best < px) {
      vec3 c = shade(uCam + rd*(hit ? t : bt), rd);
      c = c/(1. + max(max(c.r, max(c.g, c.b)) - .85, 0.));
      col = mix(c, col, hit ? 0. : smoothstep(0., px, best));
    }
  }
  col = pow(clamp(col, 0., 1.), vec3(1./2.2));
  o = vec4(col + (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233)))*43758.5453) - .5)/255., 1.);
}`;

const VERT = `#version 300 es
void main(){ vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); gl_Position = vec4(p*2. - 1., 0., 1.); }`;

export const CAM = 5;

export function createInk(canvas) {
  const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, depth: false, powerPreference: 'default' });
  if (!gl || !gl.getExtension('EXT_color_buffer_float')) return null;

  const later = gl.getExtension('KHR_parallel_shader_compile');
  const program = frag => {
    const p = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, frag]]) {
      const s = gl.createShader(type);
      gl.shaderSource(s, src); gl.compileShader(s); gl.attachShader(p, s);
      p.log = s;
    }
    gl.linkProgram(p);
    return p;
  };
  const pre = program(PRE), main = program(MAIN);
  const setters = p => {
    const out = {}, n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
    for (let i = 0; i < n; i++) {
      const u = gl.getActiveUniform(p, i), at = gl.getUniformLocation(p, u.name);
      out[u.name] = {
        [gl.FLOAT]: v => gl.uniform1f(at, v), [gl.INT]: v => gl.uniform1i(at, v), [gl.SAMPLER_2D]: v => gl.uniform1i(at, v),
        [gl.FLOAT_VEC2]: v => gl.uniform2fv(at, v), [gl.FLOAT_VEC3]: v => gl.uniform3fv(at, v), [gl.FLOAT_VEC4]: v => gl.uniform4fv(at, v),
      }[u.type];
    }
    return out;
  };
  let uPre, uMain;
  const tex = gl.createTexture(), fbo = gl.createFramebuffer();
  gl.bindVertexArray(gl.createVertexArray());
  const CELL = 6;
  let w = 0, h = 0, cw = 0, ch = 0;

  return {
    // the shaders compile in the background; the page is readable meanwhile
    ready() {
      if (uMain) return true;
      if (later && ![pre, main].every(p => gl.getProgramParameter(p, later.COMPLETION_STATUS_KHR))) return false;
      for (const p of [pre, main]) if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
        this.failed = true; console.error('ink shader', gl.getProgramInfoLog(p), gl.getShaderInfoLog(p.log)); return false;
      }
      uPre = setters(pre); uMain = setters(main);
      return true;
    },
    resize(cssW, cssH, scale) {
      w = Math.max(2, Math.round(cssW*scale)); h = Math.max(2, Math.round(cssH*scale));
      canvas.width = w; canvas.height = h;
      cw = Math.ceil(w/CELL); ch = Math.ceil(h/CELL);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG16F, cw, ch, 0, gl.RG, gl.HALF_FLOAT, null);
      for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    },
    draw(u) {
      u.uRes = [w, h]; u.uAsp = w/h; u.uCell = CELL; u.uPre = 0;
      gl.useProgram(pre);
      for (const k in uPre) uPre[k](u[k]);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo); gl.viewport(0, 0, cw, ch); gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.useProgram(main);
      for (const k in uMain) uMain[k](u[k]);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, w, h); gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
}
