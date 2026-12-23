The photo service has not answered for ten minutes. You can ask for a restart here:

```iui
interface RestartPhotos version "1.0" {
  state { reason: string = "Not answering" }
  view {
    TextInput("Reason", bind: reason, maxLength: 80)
    Button("Ask for a restart", tone: "danger", action: ask, disabled: length(reason) == 0)
  }
  action ask { request("service.restart", service: "photos", reason: reason) }
}
```

You will be asked to confirm it first.
