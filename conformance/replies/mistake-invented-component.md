Here is your dashboard:

```iui
interface Dashboard version "1.0" {
  state { visitors: integer = 1200 }
  view {
    Heading("Site visitors")
    Card(title: "Today", icon: "users") { Metric("Visitors", visitors) }
    Slider("Visitors", bind: visitors, min: 0, max: 5000)
    Metric("Per hour", format(visitors / 24, 1))
  }
}
```
