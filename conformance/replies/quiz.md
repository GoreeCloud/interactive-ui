Sure! Pick your answers and then check them.

```iui
interface PlanetQuiz version "1.0" {
  state { largest: string = "Earth"; closest: string = "Venus"; checked: boolean = false }
  computed {
    points = (largest == "Jupiter" ? 1 : 0) + (closest == "Mercury" ? 1 : 0)
  }
  view {
    Heading("Planet quiz")
    Select("Which planet is the largest?", options: ["Earth", "Jupiter", "Saturn"], bind: largest)
    Select("Which is closest to the Sun?", options: ["Venus", "Mars", "Mercury"], bind: closest)
    Button("Check my answers", action: check)
    When(checked) {
      Metric("Score", concat(points, " of 2"), tone: "info")
      When(points == 2) { Status("Everything is right!", tone: "success") }
      Else { Text("Hint: one planet has more mass than all the others together.") }
      Button("Try again", action: again, tone: "neutral")
    }
  }
  action check { checked = true }
  action again { state.reset() }
}
```
