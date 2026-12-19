import React, { useCallback, useEffect, useRef } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import { toCreasedNormals } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { Spinner } from "../atoms/Spinner";
import type { CameraPreset, PlateMeshPayload } from "../../types/converter";

interface PlateViewport3DProps {
  meshPayload: PlateMeshPayload | null;
  printerName: string;
  loading: boolean;
  loadingLabel: string;
  cameraPreset: CameraPreset;
  autoRotate: boolean;
  simplifiedBadgeLabel?: string;
  simplifiedBadgeTooltip?: string;
  filamentColorOverrides?: Record<number, string>;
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

  // Base oscura texturizada en tonos grafito neutro
  const grad = ctx.createRadialGradient(
    size * 0.5,
    size * 0.5,
    size * 0.08,
    size * 0.5,
    size * 0.5,
    size * 0.72
  );
  grad.addColorStop(0, "#1c2029");
  grad.addColorStop(0.7, "#141820");
  grad.addColorStop(1, "#0e1117");
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, size, size);

  // Grano PEI sutil
  let seed = 1337;
  const rand = () => {
    seed = (seed * 1664525 + 1013904223) % 4294967296;
    return seed / 4294967296;
  };
  for (let i = 0; i < 16000; i++) {
    const x = rand() * size;
    const y = rand() * size;
    const r = 0.6 + rand() * 1.4;
    const alpha = 0.035 + rand() * 0.1;
    ctx.fillStyle =
      rand() > 0.38
        ? `rgba(148,163,184,${alpha})`
        : `rgba(100,116,139,${alpha})`;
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
  ctx.fillStyle = "rgba(186, 230, 253, 0.85)";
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

  ctx.fillStyle = "rgba(17, 19, 25, 0.9)";
  ctx.beginPath();
  ctx.roundRect(22, 11, 212, 42, 10);
  ctx.fill();
  ctx.strokeStyle = "rgba(56, 189, 248, 0.48)";
  ctx.lineWidth = 2;
  ctx.stroke();

  ctx.fillStyle = "#f1f5f9";
  ctx.font = "600 23px -apple-system, BlinkMacSystemFont, sans-serif";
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
  sprite.scale.set(38, 9.5, 1);
  return sprite;
}

function normalizeHexColor(raw?: string): string {
  const trimmed = (raw || "").trim();
  const body = trimmed.startsWith("#") ? trimmed.slice(1) : trimmed;
  if (/^[0-9a-fA-F]{6,8}$/.test(body)) {
    return `#${body.slice(0, 6)}`;
  }
  return "#94a3b8";
}

function adjustFilamentColor(hex: string): THREE.Color {
  const cleanHex = normalizeHexColor(hex);
  const col = new THREE.Color(cleanHex);
  const lum = 0.2126 * col.r + 0.7152 * col.g + 0.0722 * col.b;
  if (lum < 0.025) {
    // Levantar negros puros hacia grafito neutro (sin tinte azul) para distinguir relieves
    const lift = new THREE.Color("#26282e");
    col.lerp(lift, 0.85);
  } else if (lum > 0.92) {
    // Atenuar levemente blancos puros para evitar saturacion plana bajo luz directa
    col.multiplyScalar(0.94);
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
  simplifiedBadgeLabel,
  simplifiedBadgeTooltip,
  filamentColorOverrides,
}) => {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const modelGroupRef = useRef<THREE.Group | null>(null);
  const fitBoundsRef = useRef<{ center: THREE.Vector3; radius: number }>({
    center: new THREE.Vector3(0, 14, 0),
    radius: 135,
  });
  const cameraPresetRef = useRef<CameraPreset>(cameraPreset);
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
  const partMaterialsRef = useRef<
    Array<{
      extruderIndex: number;
      baseColorHex: string;
      material: THREE.MeshStandardMaterial;
    }>
  >([]);

  cameraPresetRef.current = cameraPreset;

  const frameCamera = useCallback((preset: CameraPreset) => {
    const cam = cameraRef.current;
    const controls = controlsRef.current;
    if (!cam || !controls) return;

    const { center, radius } = fitBoundsRef.current;
    const safeRadius = Math.max(radius, 35);
    const vFov = THREE.MathUtils.degToRad(cam.fov);
    const hFov = 2 * Math.atan(Math.tan(vFov / 2) * Math.max(cam.aspect, 0.6));
    const effFov = Math.min(vFov, hFov);
    const dist = Math.max(160, (safeRadius / Math.sin(effFov / 2)) * 1.22);

    controls.target.set(center.x, Math.max(center.y * 0.85, 8), center.z);
    controls.minDistance = Math.max(40, safeRadius * 0.5);
    controls.maxDistance = Math.max(900, dist * 3.2);

    const target = controls.target;
    if (preset === "perspective") {
      const dir = new THREE.Vector3(0.62, 0.52, 0.68).normalize();
      cam.position.copy(target).addScaledVector(dir, dist);
    } else if (preset === "top") {
      cam.position.set(target.x, target.y + dist * 1.08, target.z + dist * 0.05);
    } else if (preset === "front") {
      cam.position.set(target.x, target.y + dist * 0.14, target.z + dist * 1.04);
    }
    controls.update();
  }, []);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const scene = new THREE.Scene();
    sceneRef.current = scene;
    const width = container.clientWidth || 640;
    const height = container.clientHeight || 480;

    const camera = new THREE.PerspectiveCamera(42, width / height, 0.5, 4000);
    camera.position.set(220, 190, 240);
    cameraRef.current = camera;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      powerPreference: "high-performance",
    });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setSize(width, height);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.NeutralToneMapping;
    renderer.toneMappingExposure = 1.05;
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    container.appendChild(renderer.domElement);

    const pmrem = new THREE.PMREMGenerator(renderer);
    const roomEnv = new RoomEnvironment();
    const envRT = pmrem.fromScene(roomEnv, 0.04);
    scene.environment = envRT.texture;
    scene.environmentIntensity = 0.42;

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.07;
    controls.minDistance = 60;
    controls.maxDistance = 1200;
    controls.maxPolarAngle = Math.PI * 0.49;
    controls.target.set(0, 14, 0);
    controlsRef.current = controls;

    // Iluminacion neutra de estudio para respetar los colores reales del filamento
    const hemi = new THREE.HemisphereLight(0xffffff, 0x262a34, 0.68);
    scene.add(hemi);

    const keyLight = new THREE.DirectionalLight(0xfffdf8, 1.35);
    keyLight.position.set(180, 290, 210);
    keyLight.castShadow = true;
    keyLight.shadow.mapSize.set(2048, 2048);
    keyLight.shadow.camera.left = -220;
    keyLight.shadow.camera.right = 220;
    keyLight.shadow.camera.top = 220;
    keyLight.shadow.camera.bottom = -220;
    keyLight.shadow.camera.near = 40;
    keyLight.shadow.camera.far = 900;
    keyLight.shadow.bias = -0.0004;
    keyLight.shadow.normalBias = 0.35;
    keyLight.shadow.radius = 2.5;
    scene.add(keyLight);

    const fillLight = new THREE.DirectionalLight(0xf1f5f9, 0.52);
    fillLight.position.set(-220, 160, 130);
    scene.add(fillLight);

    const rimLight = new THREE.DirectionalLight(0xe2e8f0, 0.4);
    rimLight.position.set(-40, 140, -250);
    scene.add(rimLight);

    // Cama PEI inicial
    const initW = 256;
    const initD = 256;
    const bedTex = createPeiBedTexture(initW, initD, printerName);
    const bedGeo = new THREE.BoxGeometry(initW, 2, initD);
    const bedTopMat = new THREE.MeshStandardMaterial({
      map: bedTex,
      roughness: 0.72,
      metalness: 0.18,
    });
    const bedSideMat = new THREE.MeshStandardMaterial({
      color: 0x161b26,
      roughness: 0.8,
      metalness: 0.25,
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
    bedMesh.receiveShadow = true;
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
    partMaterialsRef.current = [];
      scene.environment = null;
      envRT.dispose();
      roomEnv.dispose();
      pmrem.dispose();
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

    const nextTex = createPeiBedTexture(targetW, targetD, printerName);
    currentBed.topMat.map = nextTex;
    currentBed.topMat.needsUpdate = true;
    currentBed.tex.dispose();
    currentBed.tex = nextTex;
    currentBed.label = printerName;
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
    partMaterialsRef.current = [];

    if (!meshPayload || meshPayload.parts.length === 0) {
      const bedW = meshPayload?.bedSize[0] ?? 256;
      const bedD = meshPayload?.bedSize[1] ?? 256;
      fitBoundsRef.current = {
        center: new THREE.Vector3(0, 12, 0),
        radius: Math.hypot(bedW, bedD) * 0.42,
      };
      frameCamera(cameraPresetRef.current);
      return;
    }

    const bbox = new THREE.Box3();
    for (const part of meshPayload.parts) {
      if (part.positions.length === 0 || part.indices.length === 0) continue;

      const rawGeo = new THREE.BufferGeometry();
      rawGeo.setAttribute(
        "position",
        new THREE.BufferAttribute(part.positions, 3)
      );
      rawGeo.setIndex(new THREE.BufferAttribute(part.indices, 1));

      const triCount = part.indices.length / 3;
      let geo: THREE.BufferGeometry;
      if (!meshPayload.isSimplified && triCount <= 80_000) {
        geo = toCreasedNormals(rawGeo, Math.PI / 5);
        if (geo !== rawGeo) {
          rawGeo.dispose();
        }
      } else {
        geo = rawGeo;
        geo.computeVertexNormals();
      }

      const effectiveColorHex =
        filamentColorOverrides?.[part.extruderIndex] ?? part.colorHex;
      const mat = new THREE.MeshStandardMaterial({
        color: adjustFilamentColor(effectiveColorHex),
        roughness: 0.5,
        metalness: 0.04,
        side: THREE.DoubleSide,
        envMapIntensity: 0.55,
      });

      const mesh = new THREE.Mesh(geo, mat);
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      group.add(mesh);
      bbox.expandByObject(mesh);

      partMaterialsRef.current.push({
        extruderIndex: part.extruderIndex,
        baseColorHex: part.colorHex,
        material: mat,
      });
      disposablesRef.current.geometries.push(geo);
      disposablesRef.current.materials.push(mat);
    }

    if (!bbox.isEmpty()) {
      const sphere = new THREE.Sphere();
      bbox.getBoundingSphere(sphere);
      fitBoundsRef.current = {
        center: sphere.center.clone(),
        radius: sphere.radius,
      };

      const { widthMm, depthMm, heightMm } = meshPayload.dimensions;
      const lineMat = new THREE.LineBasicMaterial({
        color: 0x94a3b8,
        transparent: true,
        opacity: 0.5,
      });
      disposablesRef.current.materials.push(lineMat);

      const addDimLine = (p1: THREE.Vector3, p2: THREE.Vector3) => {
        const lineGeo = new THREE.BufferGeometry().setFromPoints([p1, p2]);
        disposablesRef.current.geometries.push(lineGeo);
        group.add(new THREE.Line(lineGeo, lineMat));
      };

      const yFloor = 0.4;
      const offset = 6;

      // Cota ancho X (frente)
      addDimLine(
        new THREE.Vector3(bbox.min.x, yFloor, bbox.max.z + offset),
        new THREE.Vector3(bbox.max.x, yFloor, bbox.max.z + offset)
      );
      const sx = createDimensionSprite(`${widthMm.toFixed(1)} mm`);
      sx.position.set(
        (bbox.min.x + bbox.max.x) / 2,
        yFloor + 2,
        bbox.max.z + offset + 7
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
        bbox.max.x + offset + 16,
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
        bbox.max.x + offset + 16,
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

      frameCamera(cameraPresetRef.current);
    }
  }, [meshPayload, frameCamera]);

  // Actualizar colores de filamento en vivo sin reconstruir la malla ni mover la camara
  useEffect(() => {
    for (const entry of partMaterialsRef.current) {
      const overrideHex = filamentColorOverrides?.[entry.extruderIndex];
      entry.material.color.copy(
        adjustFilamentColor(overrideHex ?? entry.baseColorHex)
      );
    }
  }, [filamentColorOverrides, meshPayload]);

  // Actualizar presets de camara
  useEffect(() => {
    frameCamera(cameraPreset);
  }, [cameraPreset, frameCamera]);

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
      {meshPayload?.isSimplified && simplifiedBadgeLabel && !loading && (
        <div
          title={simplifiedBadgeTooltip}
          className="pointer-events-auto absolute left-4 top-3 z-10 inline-flex items-center gap-1.5 rounded-full border border-[#252a36] bg-[#111319]/85 px-3 py-1 text-[11px] font-medium text-[#94a3b8] backdrop-blur-sm"
        >
          <span className="h-1.5 w-1.5 rounded-full bg-[#38bdf8]" />
          {simplifiedBadgeLabel}
        </div>
      )}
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
