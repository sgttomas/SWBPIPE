"""Read completed frames only in the disposable product export used by the window checks."""


def replace(path, marker, replacement):
    text = path.read_text()
    if text.count(marker) != 1:
        raise ValueError("Missing or ambiguous observation point in " + str(path))
    path.write_text(text.replace(marker, replacement))


def after(path, marker, statement):
    replace(path, marker, marker + "\n" + statement)


def capture(product, *, pictures):
    statement = """
        const canvas = resource.renderer.domElement;
        const meshes: object[] = [];
        const leaders: object[] = [];
        for (const layer of [resource.modelLayer,resource.resultLayer]) {
          layer.traverseVisible(object=>{
            if (object.name==="support-attachment" && object instanceof THREE.LineSegments) {
              if (layer!==resource.resultLayer || object.geometry.index) throw Error("Unexpected support line geometry");
              const ink=object.material;
              const points=object.geometry.getAttribute("position");
              const {start,count}=object.geometry.drawRange;
              if (Array.isArray(ink) || !ink.visible || !ink.colorWrite || !(ink.opacity>0)) return;
              for (let i=start;i<Math.min(start+count,points.count);i++) {
                leaders.push(new THREE.Vector3().fromBufferAttribute(points,i).applyMatrix4(object.matrixWorld).toArray());
              }
            }
            if (!(object instanceof THREE.InstancedMesh)) return;
            const material=object.material;
            if (Array.isArray(material) || !material.visible || !material.colorWrite || !(material.opacity>0)
                || !(object.geometry.drawRange.count>0)) return;
            for (let i=0;i<object.count;i++) {
              const matrix=new THREE.Matrix4();
              object.getMatrixAt(i,matrix);
              matrix.premultiply(object.matrixWorld);
              const colour=new THREE.Color();
              if (object.instanceColor) object.getColorAt(i,colour);
              meshes.push({layer:layer===resource.modelLayer?"model":"result",name:object.name,
                role:object.userData.viewportPaletteRole,key:object.userData.instanceEntityKeys[i],
                opacity:material.opacity,transparent:material.transparent,depthWrite:material.depthWrite,
                matrix:matrix.toArray(),colour:colour.getHex()});
            }
          });
        }
        const scene = {sequence,revision:this.index?.revision,origin:resource.origin,meshes,leaders,
          view:resource.camera.matrixWorldInverse.toArray(),projection:resource.camera.projectionMatrix.toArray(),
          width:canvas.width,height:canvas.height,calls:mainFrame.calls};
        Object.assign(canvas,{drawingObservation:scene});"""
    # Why: Changing quantity can replace the key without changing the model revision.
    # Mark the request before presentChange, which can submit synchronously when covered.
    pending = "Object.assign(r.renderer.domElement, {drawingPending:true});"
    if pictures:
        # Why: WebKit may discard the drawing buffer after the frame callback.
        statement += """
        Object.assign(canvas,{drawingImage:canvas.toDataURL("image/png"),imageSequence:sequence});"""
    statement += "\n        Object.assign(canvas,{drawingPending:false});"
    if not pictures:
        enabled = 'if (Reflect.get(window, "observeDrawingNodes") === true) '
        pending = enabled + pending
        statement = enabled + "{" + statement + "\n}"
    path = product / "window/view3d/src/display.ts"
    replace(path, "r.presentChange();", pending + "\n    r.presentChange();")
    # Why: By the callback the renderer's live counter describes the orientation gizmo.
    replace(path, "onAfterMainFrame: (resource, _time, sequence) =>",
            "onAfterMainFrame: (resource, _time, sequence, mainFrame) =>")
    after(path, "this.binding.afterFrame(resource.contextSnapshot.generation,this.generation,sequence);", statement)
