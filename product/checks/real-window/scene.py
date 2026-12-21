"""Read completed frames only in the disposable product export used by the window checks."""


def after(path, marker, statement):
    text = path.read_text()
    if text.count(marker) != 1:
        raise ValueError("Missing or ambiguous observation point in " + str(path))
    path.write_text(text.replace(marker, marker + "\n" + statement))


def capture(product, *, pictures):
    statement = """
        const canvas = resource.renderer.domElement;
        const meshes: object[] = [];
        for (const layer of [resource.modelLayer,resource.resultLayer]) {
          layer.traverseVisible(object=>{
            if (!(object instanceof THREE.InstancedMesh)) return;
            for (let i=0;i<object.count;i++) {
              const matrix=new THREE.Matrix4();
              object.getMatrixAt(i,matrix);
              matrix.premultiply(object.matrixWorld);
              const colour=new THREE.Color();
              if (object.instanceColor) object.getColorAt(i,colour);
              meshes.push({layer:layer===resource.modelLayer?"model":"result",name:object.name,
                role:object.userData.viewportPaletteRole,key:object.userData.instanceEntityKeys[i],
                matrix:matrix.toArray(),colour:colour.getHex()});
            }
          });
        }
        const scene = {sequence,revision:this.index?.revision,origin:resource.origin,meshes,
          view:resource.camera.matrixWorldInverse.toArray(),projection:resource.camera.projectionMatrix.toArray(),
          width:canvas.width,height:canvas.height,calls:resource.renderer.info.render.calls};
        Object.assign(canvas,{drawingObservation:scene});"""
    if pictures:
        # Why: WebKit may discard the drawing buffer after the frame callback.
        statement += """
        Object.assign(canvas,{drawingImage:canvas.toDataURL("image/png"),imageSequence:sequence});"""
    else:
        statement = 'if (Reflect.get(window, "observeDrawingNodes") === true) {' + statement + "\n}"
    after(product / "window/view3d/src/display.ts",
          "this.binding.afterFrame(resource.contextSnapshot.generation,this.generation,sequence);", statement)
