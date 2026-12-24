```iui
interface Extra version "1.0" {
  state { size: string = "S" }
  view {
    Text("Choose a size")
    Select("Size", ["S", "M"], false, bind: size)
  }
}
```
