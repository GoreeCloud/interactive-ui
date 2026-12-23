Let me build that for you.

```iui
interface Savings version "1.0" {
  state { monthly: number = 200; years: integer = 10 }
  view {
    NumberInput("Per month", bind: monthly, min: 0)
    Slider("Years", bind: years, min: 1, max: 40)
    Metric("Saved", monthly * 12 * ye