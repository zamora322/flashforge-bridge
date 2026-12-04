import React, { useEffect, useRef } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { Spinner } from "../atoms/Spinner";
import type { CameraPreset, PlateMeshPayload } from "../../types/converter";

interface PlateViewport3DProps {
  meshPayload: PlateMeshPayload | null;
  printerName: string;
  loading: boolean;
  loadingLabel: string;
  cameraPreset: CameraPreset;
  autoRotate: boolean;
}

function createPeiBedTexture(
  widthMm: number,
  depthMm: number,
  printerName: string
): THREE.CanvasTexture {
  const size = 1024;
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d")!;

  // Base oscura texturizada en tonos grafito-azul
  const grad = ctx.createRadialGradient(
    size * 0.5,
    size * 0.5,
    size * 0.08,
    size * 0.5,
    size * 0.5,
    size * 0.72
  );
  grad.addColorStop(0, "#171f2e");
  grad.addColorStop(0.7, "#101622");
  grad.addColorStop(1, "#0b0f17");
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, size, size);

  // Grano PEI metálico azul acero / plateado sutil
  let seed = 1337;
  const rand = () => {
    seed = (seed * 1664525 + 1013904223) % 4294967296;
    return seed / 4294967296;
  };
  for (let i = 0; i < 16000; i++) {
    const x = rand() * size;
    const y = rand() * size;
    const r = 0.6 + rand() * 1.4;
    const alpha = 0.04 + rand() * 0.12;
    ctx.fillStyle =
      rand() > 0.38
        ? `rgba(96,165,250,${alpha})`
        : `rgba(148,163,184,${alpha})`;
    ctx.fillRect(x, y, r, r);
  }

  // Rejilla discreta
  ctx.strokeStyle = "rgba(56, 189, 248, 0.09)";
  ctx.lineWidth = 1;
  const cells = 8;
  const step = size / cells;
  for (let i = 1; i < cells; i++) {
    const pos = i * step;
    ctx.beginPath();
    ctx.moveTo(pos, 0);
    ctx.lineTo(pos, size);
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(0, pos);
    ctx.lineTo(size, pos);
    ctx.stroke();
  }

  // Marco sutil
  ctx.strokeStyle = "rgba(56, 189, 248, 0.45)";
  ctx.lineWidth = 4;
  ctx.strokeRect(4, 4, size - 8, size - 8);

  // Etiqueta frontal
  const shortName = printerName.replace(/^Flashforge\s+/i, "");
  ctx.fillStyle = "rgba(125, 211, 252, 0.82)";
  ctx.font = "600 22px -apple-system, BlinkMacSystemFont, sans-serif";
  ctx.textAlign = "center";
  ctx.fillText(
    `${shortName} · ${Math.round(widthMm)} × ${Math.round(depthMm)} mm`,
    size / 2,
    size - 22
  );

  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 4;
  return texture;
}

function createDimensionSprite(text: string): THREE.Sprite {
  const canvas = document.createElement("canvas");
  canvas.width = 256;
  canvas.height = 64;
  const ctx = canvas.getContext("2d")!;
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  ctx.fillStyle = "rgba(17, 19, 25, 0.88)";
  ctx.beginPath();
  ctx.roundRect(18, 10, 220, 44, 10);
  ctx.fill();
  ctx.strokeStyle = "rgba(56, 189, 248, 0.45)";
  ctx.lineWidth = 2;
  ctx.stroke();

  ctx.fillStyle = "#f1f5f9";
  ctx.font = "600 24px -apple-system, BlinkMacSystemFont, sans-serif";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(text, 128, 33);

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  const mat = new THREE.SpriteMaterial({
    map: tex,
    depthTest: false,
    transparent: true,
  });
  const sprite = new THREE.Sprite(mat);
  sprite.scale.set(48, 12, 1);
  return sprite;
}

function adjustDarkFilamentColor(hex: string): THREE.Color {
  const col = new THREE.Color(hex || "#3b82f6");
  const lum = 0.2126 * col.r + 0.7152 * col.g + 0.0722 * col.b;
  if (lum < 0.05) {
    col.setRGB(0.105, 0.12, 0.15);
  }
  return col;
}

export const PlateViewport3D: React.FC<PlateViewport3DProps> = ({
  meshPayload,
  printerName,
  loading,
  loadingLabel,
  cameraPreset,
  autoRotate,
}) => {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const modelGroupRef = useRef<THREE.Group | null>(null);
  const bedMeshRef = useRef<{
    mesh: THREE.Mesh;
    topMat: THREE.MeshStandardMaterial;
    sideMat: THREE.MeshStandardMaterial;
    tex: THREE.CanvasTexture;
    geo: THREE.BoxGeometry;
    width: number;
    depth: number;
    label: string;
  } | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const disposablesRef = useRef<{
    geometries: THREE.BufferGeometry[];
    materials: THREE.Material[];
    textures: THREE.Texture[];
  }>({ geometries: [], materials: [], textures: [] });

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const scene = new THREE.Scene();
    sceneRef.current = scene;
    const width = container.clientWidth || 640;
    const height = container.clientHeight || 480;

    const camera = new THREE.PerspectiveCamera(42, width / height, 0.5, 3000);
    camera.position.set(220, 190, 240);
    cameraRef.current = camera;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      powerPreference: "high-performance",
    });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setSize(width, height);
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.15;
    container.appendChild(renderer.domElement);

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.07;
    controls.minDistance = 80;
    controls.maxDistance = 680;
    controls.maxPolarAngle = Math.PI * 0.49;
    controls.target.set(0, 16, 0);
    controlsRef.current = controls;

    // Iluminacion de estudio fria-neutra con recorte azul
    const hemi = new THREE.HemisphereLight(0xe2e8f0, 0x111827, 1.05);
    scene.add(hemi);

    const keyLight = new THREE.DirectionalLight(0xf8fafc, 1.65);
    keyLight.position.set(180, 280, 200);
    scene.add(keyLight);

    const fillLight = new THREE.DirectionalLight(0x93c5fd, 0.65);
    fillLight.position.set(-200, 140, -160);
    scene.add(fillLight);

    const rimLight = new THREE.DirectionalLight(0x38bdf8, 0.58);
    rimLight.position.set(0, 120, -240);
    scene.add(rimLight);

    // Cama PEI inicial
    const initW = 256;
    const initD = 256;
    const bedTex = createPeiBedTexture(initW, initD, printerName);
    const bedGeo = new THREE.BoxGeometry(initW, 2, initD);
    const bedTopMat = new THREE.MeshStandardMaterial({
      map: bedTex,
      roughness: 0.72,
      metalness: 0.25,
    });
    const bedSideMat = new THREE.MeshStandardMaterial({
      color: 0x161b26,
      roughness: 0.8,
      metalness: 0.3,
    });
    const bedMesh = new THREE.Mesh(bedGeo, [
      bedSideMat,
      bedSideMat,
      bedTopMat,
      bedSideMat,
      bedSideMat,
      bedSideMat,
    ]);
    bedMesh.position.set(0, -1, 0);
    scene.add(bedMesh);
    bedMeshRef.current = {
      mesh: bedMesh,
      topMat: bedTopMat,
      sideMat: bedSideMat,
      tex: bedTex,
      geo: bedGeo,
      width: initW,
      depth: initD,
      label: printerName,
    };

    const modelGroup = new THREE.Group();
    scene.add(modelGroup);
    modelGroupRef.current = modelGroup;

    let rafId = 0;
    const animate = () => {
      rafId = requestAnimationFrame(animate);
      controls.update();
      renderer.render(scene, camera);
    };
    animate();

    const observer = new ResizeObserver(() => {
      if (!container) return;
      const w = container.clientWidth;
      const h = container.clientHeight;
      if (w > 0 && h > 0) {
        camera.aspect = w / h;
        camera.updateProjectionMatrix();
        renderer.setSize(w, h);
      }
    });
    observer.observe(container);

    return () => {
      cancelAnimationFrame(rafId);
      observer.disconnect();
      controls.dispose();
      if (bedMeshRef.current) {
        bedMeshRef.current.geo.dispose();
        bedMeshRef.current.topMat.dispose();
        bedMeshRef.current.sideMat.dispose();
        bedMeshRef.current.tex.dispose();
        bedMeshRef.current = null;
      }
      for (const g of disposablesRef.current.geometries) g.dispose();
      for (const m of disposablesRef.current.materials) m.dispose();
      for (const t of disposablesRef.current.textures) t.dispose();
      disposablesRef.current = { geometries: [], materials: [], textures: [] };
      renderer.dispose();
      if (renderer.domElement.parentNode === container) {
        container.removeChild(renderer.domElement);
      }
      sceneRef.current = null;
    };
  }, []);

  // Actualizar tamano y etiqueta de cama cuando cambia impresora o payload
  useEffect(() => {
    const currentBed = bedMeshRef.current;
    if (!currentBed) return;
    const targetW = meshPayload?.bedSize[0] ?? 256;
    const targetD = meshPayload?.bedSize[1] ?? 256;

    if (
      Math.abs(currentBed.width - targetW) > 0.1 ||
      Math.abs(currentBed.depth - targetD) > 0.1
    ) {
      const nextGeo = new THREE.BoxGeometry(targetW, 2, targetD);
      currentBed.mesh.geometry = nextGeo;
      currentBed.geo.dispose();
      currentBed.geo = nextGeo;
      currentBed.width = targetW;
      currentBed.depth = targetD;
    }

    if (
      currentBed.label !== printerName ||
      Math.abs(currentBed.width - targetW) > 0.1 ||
      Math.abs(currentBed.depth - targetD) > 0.1
    ) {
      const nextTex = createPeiBedTexture(targetW, targetD, printerName);
      currentBed.topMat.map = nextTex;
      currentBed.topMat.needsUpdate = true;
      currentBed.tex.dispose();
      currentBed.tex = nextTex;
      currentBed.label = printerName;
    } else {
      // Regenerar textura tambien si cambio el tamano aunque el nombre sea igual
      const nextTex = createPeiBedTexture(targetW, targetD, printerName);
      currentBed.topMat.map = nextTex;
      currentBed.topMat.needsUpdate = true;
      currentBed.tex.dispose();
      currentBed.tex = nextTex;
    }
  }, [meshPayload?.bedSize[0], meshPayload?.bedSize[1], printerName]);

  // Actualizar geometrias cuando cambia la placa o el archivo
  useEffect(() => {
    const group = modelGroupRef.current;
    if (!group) return;

    while (group.children.length > 0) {
      group.remove(group.children[0]);
    }
    for (const g of disposablesRef.current.geometries) g.dispose();
    for (const m of disposablesRef.current.materials) m.dispose();
    for (const t of disposablesRef.current.textures) t.dispose();
    disposablesRef.current = { geometries: [], materials: [], textures: [] };

    if (!meshPayload || meshPayload.parts.length === 0) return;

    const bbox = new THREE.Box3();
    for (const part of meshPayload.parts) {
      if (part.positions.length === 0 || part.indices.length === 0) continue;
      const geo = new THREE.BufferGeometry();
      geo.setAttribute(
        "position",
        new THREE.Float32BufferAttribute(part.positions, 3)
      );
      geo.setIndex(part.indices);
      geo.computeVertexNormals();

      const mat = new THREE.MeshStandardMaterial({
        color: adjustDarkFilamentColor(part.colorHex),
        roughness: 0.45,
        metalness: 0.08,
      });

      const mesh = new THREE.Mesh(geo, mat);
      group.add(mesh);
      bbox.expandByObject(mesh);

      disposablesRef.current.geometries.push(geo);
      disposablesRef.current.materials.push(mat);
    }

    if (!bbox.isEmpty()) {
      const { widthMm, depthMm, heightMm } = meshPayload.dimensions;
      const lineMat = new THREE.LineBasicMaterial({
        color: 0x94a3b8,
        transparent: true,
        opacity: 0.55,
      });
      disposablesRef.current.materials.push(lineMat);

      const addDimLine = (p1: THREE.Vector3, p2: THREE.Vector3) => {
        const lineGeo = new THREE.BufferGeometry().setFromPoints([p1, p2]);
        disposablesRef.current.geometries.push(lineGeo);
        group.add(new THREE.Line(lineGeo, lineMat));
      };

      const yFloor = 0.4;
      const offset = 8;

      // Cota ancho X (frente)
      addDimLine(
        new THREE.Vector3(bbox.min.x, yFloor, bbox.max.z + offset),
        new THREE.Vector3(bbox.max.x, yFloor, bbox.max.z + offset)
      );
      const sx = createDimensionSprite(`${widthMm.toFixed(1)} mm`);
      sx.position.set(
        (bbox.min.x + bbox.max.x) / 2,
        yFloor + 2,
        bbox.max.z + offset + 10
      );
      group.add(sx);
      if ((sx.material as THREE.SpriteMaterial).map) {
        disposablesRef.current.textures.push(
          (sx.material as THREE.SpriteMaterial).map!
        );
      }
      disposablesRef.current.materials.push(sx.material);

      // Cota fondo Y (derecha)
      addDimLine(
        new THREE.Vector3(bbox.max.x + offset, yFloor, bbox.min.z),
        new THREE.Vector3(bbox.max.x + offset, yFloor, bbox.max.z)
      );
      const sy = createDimensionSprite(`${depthMm.toFixed(1)} mm`);
      sy.position.set(
        bbox.max.x + offset + 18,
        yFloor + 2,
        (bbox.min.z + bbox.max.z) / 2
      );
      group.add(sy);
      if ((sy.material as THREE.SpriteMaterial).map) {
        disposablesRef.current.textures.push(
          (sy.material as THREE.SpriteMaterial).map!
        );
      }
      disposablesRef.current.materials.push(sy.material);

      // Cota alto Z (esquina trasera derecha)
      addDimLine(
        new THREE.Vector3(bbox.max.x + offset, 0, bbox.min.z),
        new THREE.Vector3(bbox.max.x + offset, bbox.max.y, bbox.min.z)
      );
      const sz = createDimensionSprite(`${heightMm.toFixed(1)} mm`);
      sz.position.set(
        bbox.max.x + offset + 18,
        bbox.max.y / 2 + 4,
        bbox.min.z
      );
      group.add(sz);
      if ((sz.material as THREE.SpriteMaterial).map) {
        disposablesRef.current.textures.push(
          (sz.material as THREE.SpriteMaterial).map!
        );
      }
      disposablesRef.current.materials.push(sz.material);

      if (controlsRef.current) {
        const center = new THREE.Vector3();
        bbox.getCenter(center);
        controlsRef.current.target.set(
          center.x,
          Math.max(center.y * 0.6, 12),
          center.z
        );
        controlsRef.current.update();
      }
    }
  }, [meshPayload]);

  // Actualizar presets de camara
  useEffect(() => {
    const cam = cameraRef.current;
    const controls = controlsRef.current;
    if (!cam || !controls) return;

    const target = controls.target.clone();
    if (cameraPreset === "perspective") {
      cam.position.set(target.x + 210, target.y + 175, target.z + 230);
    } else if (cameraPreset === "top") {
      cam.position.set(target.x, 360, target.z + 18);
    } else if (cameraPreset === "front") {
      cam.position.set(target.x, target.y + 45, target.z + 320);
    }
    controls.update();
  }, [cameraPreset]);

  // Actualizar autoRotate
  useEffect(() => {
    if (controlsRef.current) {
      controlsRef.current.autoRotate = autoRotate;
      controlsRef.current.autoRotateSpeed = 1.6;
    }
  }, [autoRotate]);

  return (
    <div className="relative flex-1 overflow-hidden">
      <div
        className="pointer-events-none absolute inset-0"
        style={{
          background:
            "radial-gradient(circle at 50% 52%, rgba(59,130,246,0.09) 0%, rgba(11,12,16,0) 68%)",
        }}
      />
      <div ref={containerRef} className="h-full w-full" />
      {loading && (
        <div className="pointer-events-none absolute inset-0 flex items-center justify-center bg-[#0b0c10]/45 backdrop-blur-[1px]">
          <div className="flex items-center gap-2.5 rounded-xl border border-[#252a36] bg-[#111319]/95 px-4 py-2.5 text-xs text-[#f1f5f9]">
            <Spinner size="sm" ariaLabel={loadingLabel} />
            {loadingLabel}
          </div>
        </div>
      )}
    </div>
  );
};
