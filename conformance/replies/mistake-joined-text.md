```iui
interface Greeting version "1.0" {
  state { name: string = "Sam" }
  view {
    TextInput("Your name", bind: name)
    Text("Hello, " + name + "!")
    Metric("Letters", length(name))
  }
}
```
