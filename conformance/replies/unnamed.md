Pick a direction and an amount:

```iui
interface Cups version "1.0" {
  state { amount: number = 2; direction: string = "Cups to milliliters"; coats: integer = 2 }
  computed { result = direction == "Cups to milliliters" ? amount * 236.588 : amount / 236.588 }
  view {
    Heading("Cups and milliliters", 1)
    Select("Direction", ["Cups to milliliters", "Milliliters to cups"], bind: direction)
    Slider("Coats", 1, 4, bind: coats)
    Metric("Result", format(result, 2))
    Chart("Both", "bar", ["Amount", "Result"], [amount, result])
    Table("Sizes", ["Cups", "mL"], [[1, 237], [2, 473]])
    Progress(amount, 10, label: "Of ten cups")
  }
}
```
