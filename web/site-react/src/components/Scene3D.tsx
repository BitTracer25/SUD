import { useEffect, useRef } from 'react';
import * as THREE from 'three';

interface Scene3DProps {
  active: number;
  pulseKey: number;
  onDragChange: (dragged: boolean) => void;
  resetSignal: number;
}

export default function Scene3D({ active, pulseKey, onDragChange, resetSignal }: Scene3DProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const activeRef = useRef(active);
  const dragRef = useRef({ rx: 0, ry: 0, vx: 0, vy: 0, dragging: false, lx: 0, ly: 0 });
  const cradleRef = useRef({ amp: 0.28, ph: 0 });

  useEffect(() => {
    activeRef.current = active;
  }, [active]);

  useEffect(() => {
    if (pulseKey > 0) {
      cradleRef.current.amp = 0.65;
      cradleRef.current.ph = 0;
    }
  }, [pulseKey]);

  useEffect(() => {
    dragRef.current.rx = 0;
    dragRef.current.ry = 0;
    dragRef.current.vx = 0;
    dragRef.current.vy = 0;
  }, [resetSignal]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setSize(window.innerWidth, window.innerHeight);

    const scene = new THREE.Scene();
    scene.fog = new THREE.FogExp2(0x070a12, 0.032);
    const camera = new THREE.PerspectiveCamera(46, window.innerWidth / window.innerHeight, 0.1, 120);
    camera.position.set(0, 0, 10.6);

    scene.add(new THREE.AmbientLight(0xdce6ff, 0.6));
    const rim = new THREE.PointLight(0xff8a3d, 52, 30);
    rim.position.set(5, 4, 5);
    scene.add(rim);

    const groups = Array.from({ length: 8 }, () => {
      const g = new THREE.Group();
      g.visible = false;
      scene.add(g);
      return g;
    });

    // 0: Brutalist monoliths
    for (let i = 0; i < 10; i++) {
      const s = i % 2 === 0 ? -1 : 1;
      const h = 5 + (i % 4) * 1.4;
      const m = new THREE.LineSegments(
        new THREE.EdgesGeometry(new THREE.BoxGeometry(1.6, h, 1.6)),
        new THREE.LineBasicMaterial({ color: i % 3 === 0 ? 0xff8a3d : 0x7aa2ff, transparent: true, opacity: 0.45 })
      );
      m.position.set(s * (3.8 + (i % 2)), h / 2 - 3.5, -Math.floor(i / 2) * 3.8);
      groups[0].add(m);
    }

    // 1: Helical glass spiral
    const sp: THREE.Vector3[] = [];
    for (let i = 0; i <= 72; i++) {
      const a = i * 0.25;
      sp.push(new THREE.Vector3(Math.cos(a) * 2.5, (i / 72 - 0.5) * 6.5, Math.sin(a) * 2.5));
    }
    groups[1].add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(sp), new THREE.LineBasicMaterial({ color: 0x7aa2ff, transparent: true, opacity: 0.6 })));
    groups[1].add(new THREE.Mesh(new THREE.CylinderGeometry(0.05, 0.05, 7, 10), new THREE.MeshBasicMaterial({ color: 0xff8a3d })));

    // 2: Upright 12 o'clock Sudarshan Coin
    const c = document.createElement('canvas');
    c.width = 512;
    c.height = 512;
    const g2 = c.getContext('2d')!;
    const gr = g2.createRadialGradient(256, 256, 20, 256, 256, 256);
    gr.addColorStop(0, '#ff9f5e');
    gr.addColorStop(0.6, '#d97236');
    gr.addColorStop(1, '#7a3412');
    g2.fillStyle = gr;
    g2.fillRect(0, 0, 512, 512);
    g2.fillStyle = '#120902';
    g2.font = 'bold 26px monospace';
    g2.textAlign = 'center';
    const lbl = 'SUDARSHAN COIN';
    for (let i = 0; i < lbl.length; i++) {
      const a = -Math.PI / 2 - 0.78 + (i / (lbl.length - 1)) * 1.56;
      g2.save();
      g2.translate(256 + Math.cos(a) * 170, 256 + Math.sin(a) * 170);
      g2.rotate(a + Math.PI / 2);
      g2.fillText(lbl[i], 0, 0);
      g2.restore();
    }
    const cTex = new THREE.CanvasTexture(c);
    cTex.center.set(0.5, 0.5);
    cTex.rotation = Math.PI / 2;
    const disc = new THREE.Mesh(new THREE.CylinderGeometry(2.2, 2.2, 0.32, 72), [
      new THREE.MeshStandardMaterial({ color: 0xd97236, metalness: 0.9, roughness: 0.25 }),
      new THREE.MeshStandardMaterial({ map: cTex, metalness: 0.9, roughness: 0.25 }),
      new THREE.MeshStandardMaterial({ color: 0xd97236, metalness: 0.9, roughness: 0.25 })
    ]);
    disc.rotation.x = Math.PI / 2;
    groups[2].add(disc);
    const dShape = new THREE.Shape();
    dShape.moveTo(0, 0.34); dShape.lineTo(0.34, 0); dShape.lineTo(0, -0.34); dShape.lineTo(-0.34, 0); dShape.closePath();
    const dGeo = new THREE.ExtrudeGeometry(dShape, { depth: 0.08, bevelEnabled: true, bevelThickness: 0.05, bevelSize: 0.05, bevelSegments: 2 });
    const dMat = new THREE.MeshPhysicalMaterial({ color: 0x090b10, roughness: 0.06, clearcoat: 1 });
    [[-0.55, 0.55], [0.55, 0.55], [-0.55, -0.55]].forEach(([x, y]) => {
      const m = new THREE.Mesh(dGeo, dMat);
      m.position.set(x, y, 0.16);
      groups[2].add(m);
    });

    // 3: Lattice shield
    groups[3].add(new THREE.Mesh(new THREE.IcosahedronGeometry(2.6, 1), new THREE.MeshBasicMaterial({ color: 0x7aa2ff, wireframe: true, transparent: true, opacity: 0.45 })));
    groups[3].add(new THREE.Mesh(new THREE.OctahedronGeometry(1.0, 0), new THREE.MeshBasicMaterial({ color: 0xff8a3d, wireframe: true })));

    // 4: Optical loom
    groups[4].add(new THREE.LineSegments(new THREE.EdgesGeometry(new THREE.BoxGeometry(0.14, 5.6, 3.6)), new THREE.LineBasicMaterial({ color: 0xff8a3d })));
    for (let i = 0; i < 16; i++) {
      const y = (i / 15 - 0.5) * 5.0;
      groups[4].add(new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(-7, y, 0), new THREE.Vector3(7, y, 0)]), new THREE.LineBasicMaterial({ color: 0x7aa2ff, transparent: true, opacity: 0.35 })));
    }

    // 5: Newton's cradle
    const pivots: THREE.Group[] = [];
    for (let i = 0; i < 7; i++) {
      const p = new THREE.Group();
      p.position.set((i - 3) * 1.0, 2.4, 0);
      p.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0, 0), new THREE.Vector3(0, -2.5, 0)]), new THREE.LineBasicMaterial({ color: 0x7aa2ff, transparent: true, opacity: 0.5 })));
      const b = new THREE.Mesh(new THREE.SphereGeometry(0.48, 24, 18), new THREE.MeshPhysicalMaterial({ color: 0x0c101b, metalness: 0.85, roughness: 0.2, clearcoat: 1 }));
      b.position.y = -2.5;
      const eq = new THREE.Mesh(new THREE.TorusGeometry(0.49, 0.025, 8, 32), new THREE.MeshBasicMaterial({ color: 0xff8a3d }));
      eq.rotation.x = Math.PI / 2;
      b.add(eq);
      p.add(b);
      pivots.push(p);
      groups[5].add(p);
    }

    // 6: Cryptex rings
    const cRings: THREE.Mesh[] = [];
    for (let i = 0; i < 5; i++) {
      const r = new THREE.Mesh(new THREE.CylinderGeometry(1.6, 1.6, 0.78, 32, 1, true), new THREE.MeshBasicMaterial({ color: i % 2 === 0 ? 0xff8a3d : 0x7aa2ff, wireframe: true, transparent: true, opacity: 0.55 }));
      r.rotation.z = Math.PI / 2;
      r.position.x = (i - 2) * 0.9;
      cRings.push(r);
      groups[6].add(r);
    }

    // 7: Checksum seal
    const sO = new THREE.Mesh(new THREE.TorusGeometry(2.6, 0.06, 12, 64), new THREE.MeshBasicMaterial({ color: 0x7aa2ff, wireframe: true, transparent: true, opacity: 0.5 }));
    const sI = new THREE.Mesh(new THREE.TorusGeometry(1.7, 0.05, 12, 48), new THREE.MeshBasicMaterial({ color: 0xff8a3d, wireframe: true, transparent: true, opacity: 0.7 }));
    groups[7].add(sO, sI);

    const onDown = (e: PointerEvent) => {
      if ((e.target as HTMLElement).closest('header, a, button, label, input, .stage-rail')) return;
      dragRef.current.dragging = true;
      dragRef.current.lx = e.clientX;
      dragRef.current.ly = e.clientY;
    };
    const onMove = (e: PointerEvent) => {
      if (!dragRef.current.dragging) return;
      dragRef.current.vy = (e.clientX - dragRef.current.lx) * 0.007;
      dragRef.current.vx = (e.clientY - dragRef.current.ly) * 0.007;
      dragRef.current.ry += dragRef.current.vy;
      dragRef.current.rx += dragRef.current.vx;
      dragRef.current.lx = e.clientX;
      dragRef.current.ly = e.clientY;
      onDragChange(true);
    };
    const onUp = () => { dragRef.current.dragging = false; };
    const onResize = () => {
      camera.aspect = window.innerWidth / window.innerHeight;
      camera.updateProjectionMatrix();
      renderer.setSize(window.innerWidth, window.innerHeight);
    };

    window.addEventListener('pointerdown', onDown);
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('resize', onResize);

    let raf = 0;
    const animate = () => {
      const idx = activeRef.current;
      groups.forEach((g, i) => {
        g.visible = i === idx;
        if (g.visible) {
          g.rotation.y = dragRef.current.ry;
          g.rotation.x = dragRef.current.rx;
        }
      });
      if (!reduced) {
        groups[1].rotation.z += 0.002;
        groups[3].rotation.y += 0.004;
        cradleRef.current.ph += 0.055;
        cradleRef.current.amp *= 0.992;
        const a = Math.sin(cradleRef.current.ph) * cradleRef.current.amp;
        pivots[0].rotation.z = Math.min(0, a);
        pivots[6].rotation.z = Math.max(0, a);
        cRings.forEach((r, i) => { r.rotation.x += i % 2 === 0 ? 0.005 : -0.005; });
        sO.rotation.z += 0.003;
        sI.rotation.z -= 0.006;
      }
      if (!dragRef.current.dragging) {
        dragRef.current.rx += dragRef.current.vx;
        dragRef.current.ry += dragRef.current.vy;
        dragRef.current.vx *= 0.92;
        dragRef.current.vy *= 0.92;
      }
      renderer.render(scene, camera);
      raf = requestAnimationFrame(animate);
    };
    animate();

    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('pointerdown', onDown);
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('resize', onResize);
      renderer.dispose();
    };
  }, [onDragChange]);

  return <canvas ref={canvasRef} className="stage-canvas" aria-label="Interactive 3D Stage — drag to inspect" />;
}
