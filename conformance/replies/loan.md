A loan's monthly payment depends on the amount, the yearly rate and how long you take to repay it. Try your own numbers:

```iui
interface LoanPayment version "1.0" {
  state { amount: number = 15000; rate: number = 6.5; years: integer = 5 }
  computed {
    months = years * 12
    monthly_rate = rate / 100 / 12
    growth = pow(1 + monthly_rate, months)
    payment = monthly_rate == 0 ? amount / months : amount * monthly_rate * growth / (growth - 1)
    total = payment * months
    interest = total - amount
  }
  view {
    Heading("Loan payment")
    NumberInput("Amount", bind: amount, min: 100, max: 1000000, unit: "USD")
    Slider("Yearly rate", bind: rate, min: 0, max: 25, step: 0.25, unit: "%")
    Slider("Years", bind: years, min: 1, max: 30)
    Metric("Monthly payment", format(payment, 2), unit: "USD")
    Metric("Total interest", format(interest, 2), unit: "USD")
    Chart("What you repay", kind: "bar", labels: ["Borrowed", "Interest"], values: [amount, round(interest, 2)], unit: "USD")
  }
}
```

This assumes a fixed rate and equal monthly payments. Fees and insurance are not included.
