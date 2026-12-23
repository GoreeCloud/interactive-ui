**Tip**

```iui
interface Tip version "1.0" {
  state { bill: number = 50; percent: integer = 18 }
  view {
    NumberInput("Bill", bind: bill, min: 0)
    Slider("Tip", bind: percent, min: 0, max: 40, unit: "%")
    Metric("Tip", format(bill * percent / 100, 2))
  }
}
```

**Temperature**

```iui
interface Temperature version "1.0" {
  state { celsius: number = 20 }
  view {
    Slider("Celsius", bind: celsius, min: -40, max: 50, unit: "°C")
    Metric("Fahrenheit", format(celsius * 9 / 5 + 32, 1), unit: "°F")
  }
}
```
