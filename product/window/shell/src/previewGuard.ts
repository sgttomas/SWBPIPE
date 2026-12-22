    // W-10, O6: an operation that requires preview (a reconnect, a bend
    // insertion) is never applied without one; route it to batch review.
    if (operationRequiresPreview(intent?.change?.change_kind)) {
      const reconnect = intent.change.change_kind === "reconnect_pipe_run";
      // Repair e (D F4): said after the queueing has returned, and as what it did: R9, on the row (outcomeWords.ts
      // routedToBatchReview, which names batch review's panel as shown).
      const queued = await handleQueueOperationBatch({ batch_id: `${reconnect ? "reconnect" : "preview"}-${intentKey(intent)}`, operations: [structuredClone(intent)] });
      // A queued row's change is one the Review panel lists: its top keeps the line, in the row's words.
      setOperationMessage(routedToBatchReview(intent.change.change_kind, queued));
      return { kind: "routed", changeKind: intent.change.change_kind, queued };
    }
    if (binding.form === "commit" && batchRequiresPreview(batch)) return editorRefusal(`Nothing was applied. ${PREVIEW_REQUIRED_REASON(batch)}`);
