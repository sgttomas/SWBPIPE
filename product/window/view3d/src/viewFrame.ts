import { Box3, Matrix4, Vector3 } from "three";
import type { Bounds3, Vec3 } from "./geometry.js";

/** Orient the presentation in model space. The model coordinates and the solved vectors stay put. */
export function viewFrame(up: Vec3) {
  const right = up.x ? new Vector3(0,1,0) : new Vector3(1,0,0);
  return new Matrix4().makeBasis(right, new Vector3().copy(up), new Vector3().crossVectors(right,up));
}

export function viewBounds(bounds: Bounds3, frame: Matrix4) {
  return new Box3(new Vector3().copy(bounds.min), new Vector3().copy(bounds.max))
    .applyMatrix4(frame.clone().transpose());
}
