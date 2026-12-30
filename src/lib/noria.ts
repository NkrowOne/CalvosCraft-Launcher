import {
  AdditiveBlending,
  BufferAttribute,
  BufferGeometry,
  CanvasTexture,
  Color,
  DirectionalLight,
  Euler,
  Group,
  HemisphereLight,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  MeshLambertMaterial,
  PerspectiveCamera,
  Points,
  PointsMaterial,
  Scene,
  Vector3,
  WebGLRenderer,
} from 'three';
import type { Moment } from './daytime';
import model from './noria-model.json';

/** El trozo del paisaje que ocupa la rueda, en puntos de la imagen, que mide 1680 × 1050. */
export const WHEEL_BOX = { x: 620, y: 70, width: 560, height: 700 };
const IMAGE = { width: 1680, height: 1050 };

const LAP = 130; // Segundos por vuelta: el doble que en el servidor, para que acompañe sin distraer
const START = 9; // Grados: la postura de la miniatura
const FRAME = 1000 / 30;
const RADIUS = 16;

const rad = (degrees: number) => (degrees * Math.PI) / 180;

/** La cámara con la que se dibujó el paisaje (web/portada/crear_launcher.py, en Calvoscraft), desde el eje de la rueda */
const AXIS = new Vector3(-84.5, 98.5, 44.5);
const EYE = new Vector3(-112, 95, 2).sub(AXIS);
const YAW = rad(-34);
const PITCH = rad(5);
const FORWARD = new Vector3(-Math.sin(YAW) * Math.cos(PITCH), -Math.sin(PITCH), Math.cos(YAW) * Math.cos(PITCH));

/** Centro, medidas, giro en grados y pintura de cada caja. Las pinturas que no están en la lista son luces. */
type Box = number[];
const LIGHT = model.paints.length;
const CABIN_PAINTS = ['#fac42c', '#3aa0de', '#ee6252', '#1c3068'];

const LOOK = {
  dia: { sun: 3.6, sky: 2.4, air: '#e2eeff', ground: '#a3ad9c', bulb: '#ffeda6', glow: 0 },
  noche: { sun: 0.7, sky: 2.1, air: '#ffe6b8', ground: '#c9a878', bulb: '#fff6b8', glow: 1 },
};

const CORNERS = [-0.5, 0.5].flatMap((x) => [-0.5, 0.5].flatMap((y) => [-0.5, 0.5].map((z) => new Vector3(x, y, z))));
const SIDES: [number[], Vector3][] = [
  [[4, 6, 7, 5], new Vector3(1, 0, 0)],
  [[0, 1, 3, 2], new Vector3(-1, 0, 0)],
  [[2, 3, 7, 6], new Vector3(0, 1, 0)],
  [[0, 4, 5, 1], new Vector3(0, -1, 0)],
  [[1, 5, 7, 3], new Vector3(0, 0, 1)],
  [[0, 2, 6, 4], new Vector3(0, 0, -1)],
];

/** Todas las cajas en una sola pieza, para dibujarlas de una vez. */
function merge(boxes: Box[], paint: (box: Box) => Color): BufferGeometry {
  const position = new Float32Array(boxes.length * 72);
  const normal = new Float32Array(boxes.length * 72);
  const color = new Float32Array(boxes.length * 72);
  const index: number[] = [];
  const turn = new Matrix4();
  const corner = new Vector3();
  let n = 0;
  for (const box of boxes) {
    const [x, y, z, a, b, c, rx = 0, ry = 0, rz = 0] = box;
    turn.makeRotationFromEuler(new Euler(rad(rx), rad(ry), rad(rz), 'ZYX'));
    const tone = paint(box);
    for (const [corners, side] of SIDES) {
      index.push(n, n + 1, n + 2, n, n + 2, n + 3);
      const facing = side.clone().applyMatrix4(turn);
      for (const i of corners) {
        corner.copy(CORNERS[i]).multiply(new Vector3(a, b, c)).applyMatrix4(turn);
        position.set([corner.x + x, corner.y + y, corner.z + z], n * 3);
        normal.set(facing.toArray(), n * 3);
        color.set(tone.toArray(), n * 3);
        n++;
      }
    }
  }
  const result = new BufferGeometry();
  result.setAttribute('position', new BufferAttribute(position, 3));
  result.setAttribute('normal', new BufferAttribute(normal, 3));
  result.setAttribute('color', new BufferAttribute(color, 3));
  result.setIndex(index);
  return result;
}

const isLight = (box: Box) => box[9] === LIGHT;

/** El resplandor de una bombilla: un punto que se apaga hacia fuera. */
function halo(): CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 64;
  const draw = canvas.getContext('2d')!;
  const fade = draw.createRadialGradient(32, 32, 0, 32, 32, 32);
  fade.addColorStop(0, 'rgba(255, 224, 130, 0.8)');
  fade.addColorStop(0.3, 'rgba(255, 205, 90, 0.26)');
  fade.addColorStop(1, 'rgba(255, 190, 70, 0)');
  draw.fillStyle = fade;
  draw.fillRect(0, 0, 64, 64);
  return new CanvasTexture(canvas);
}

/**
 * La rueda de la noria, en 3D sobre el paisaje, que se dibujó sin ella. Las patas y el andén son los del paisaje: aquí
 * solo recortan la rueda por donde pasa por detrás.
 */
export class Wheel {
  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly camera = new PerspectiveCamera(64, IMAGE.width / IMAGE.height, 5, 200);
  private readonly wheel = new Group();
  private readonly cabins: Group[] = [];
  private readonly trash: { dispose(): void }[] = [];
  private angle = rad(START);
  private frame = 0;
  private last = 0;

  /** Falla si el equipo no puede dibujar en 3D */
  constructor(canvas: HTMLCanvasElement, moment: Moment) {
    this.renderer = new WebGLRenderer({ canvas, alpha: true, antialias: true, powerPreference: 'low-power' });
    const { x, y, width, height } = WHEEL_BOX;
    this.camera.setViewOffset(IMAGE.width, IMAGE.height, x, y, width, height);
    this.camera.position.copy(EYE);
    this.camera.lookAt(EYE.clone().add(FORWARD));

    const look = LOOK[moment];
    const sun = new DirectionalLight('#fff3dc', look.sun);
    sun.position.set(-0.42, 0.62, -0.4);
    this.scene.add(sun, new HemisphereLight(look.air, look.ground, look.sky));

    const painted = this.keep(new MeshLambertMaterial({ vertexColors: true }));
    const lit = this.keep(new MeshBasicMaterial({ color: look.bulb }));
    const cover = this.keep(new MeshBasicMaterial({ colorWrite: false }));
    const paints = model.paints.map((p) => new Color(`#${p}`));
    const add = (to: Group | Scene, boxes: Box[], paint = (box: Box) => paints[box[9]]) => {
      to.add(new Mesh(this.keep(merge(boxes.filter((b) => !isLight(b)), paint)), painted));
      to.add(new Mesh(this.keep(merge(boxes.filter(isLight), () => paints[0])), lit));
    };

    const covers = new Mesh(this.keep(merge(model.covers, () => paints[0])), cover);
    covers.renderOrder = -1;
    this.scene.add(covers, this.wheel);
    add(this.wheel, model.wheel);
    for (let i = 0; i < 8; i++) {
      const cabin = new Group();
      const own = new Color(CABIN_PAINTS[i % 4]);
      add(cabin, model.cabin, (box) => (box[10] ? own : paints[box[9]]));
      this.cabins.push(cabin);
      this.scene.add(cabin);
    }

    if (look.glow) {
      const at = model.wheel.filter(isLight).flatMap((b) => b.slice(0, 3));
      const points = this.keep(new BufferGeometry());
      points.setAttribute('position', new BufferAttribute(new Float32Array(at), 3));
      const glow = this.keep(new PointsMaterial({ map: this.keep(halo()), size: 4.6, opacity: look.glow, transparent: true, depthWrite: false, blending: AdditiveBlending }));
      this.wheel.add(new Points(points, glow));
    }
    this.draw();
  }

  private keep<T extends { dispose(): void }>(thing: T): T {
    this.trash.push(thing);
    return thing;
  }

  private draw() {
    this.wheel.rotation.z = this.angle;
    this.cabins.forEach((cabin, i) => {
      const a = this.angle + (i * Math.PI) / 4;
      cabin.position.set(RADIUS * Math.cos(a), RADIUS * Math.sin(a), 0);
    });
    this.renderer.render(this.scene, this.camera);
  }

  /** `width` es lo que ocupa en la pantalla. Más nitidez que la del paisaje no se notaría. */
  resize(width: number) {
    const scale = Math.min(1, (width * Math.min(2, window.devicePixelRatio || 1)) / WHEEL_BOX.width);
    this.renderer.setSize(Math.round(WHEEL_BOX.width * scale), Math.round(WHEEL_BOX.height * scale), false);
    this.draw();
  }

  /** Treinta veces por segundo: a esta velocidad no se distingue de sesenta. */
  turn(on: boolean) {
    cancelAnimationFrame(this.frame);
    if (!on) return;
    this.last = performance.now();
    const step = (now: number) => {
      this.frame = requestAnimationFrame(step);
      const passed = now - this.last;
      if (passed < FRAME - 4) return;
      this.last = now;
      this.angle = (this.angle + (Math.min(passed, 100) / 1000 / LAP) * 2 * Math.PI) % (2 * Math.PI);
      this.draw();
    };
    this.frame = requestAnimationFrame(step);
  }

  dispose() {
    cancelAnimationFrame(this.frame);
    this.trash.forEach((thing) => thing.dispose());
    this.renderer.dispose();
    this.renderer.forceContextLoss();
  }
}
