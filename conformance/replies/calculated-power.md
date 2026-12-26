Years may be a `number`; the months are still whole:

```iui
interface Mortgage version "1.0" {
  state { amount: number = 100000; rate: number = 4.5; years: number = 30 }
  computed {
    monthly = rate / 12 / 100
    months = years * 12
    payment = amount * monthly / (1 - pow(1 + monthly, -months))
  }
  view {
    Heading("Mortgage")
    NumberInput("Amount", bind: amount, min: 1, unit: "USD")
    Slider("Rate", bind: rate, min: 0.1, max: 15, step: 0.1, unit: "%")
    Slider("Years", bind: years, min: 1, max: 40, step: 0.5)
    Metric("Each month", format(payment, 2), unit: "USD")
  }
}
```
