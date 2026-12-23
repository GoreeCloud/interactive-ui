Here are two ways to think about it: cost, and how often you drive.

```iui
interface CarOrTransit version "1.0" {
  state { trips: integer = 20; distance: number = 12; fuel: number = 0.15; parking: number = 6; fare: number = 2.75 }
  computed {
    car = trips * 2 * distance * fuel + trips * parking
    transit = trips * 2 * fare
    cheaper = car < transit ? "Driving" : "Public transport"
    difference = abs(car - transit)
  }
  view {
    Heading("Commute for one month")
    Slider("Days travelled", bind: trips, min: 1, max: 31)
    NumberInput("Distance one way", bind: distance, min: 0, max: 500, unit: "km")
    NumberInput("Fuel per km", bind: fuel, min: 0, max: 5, unit: "USD")
    NumberInput("Parking per day", bind: parking, min: 0, max: 200, unit: "USD")
    NumberInput("Fare per ride", bind: fare, min: 0, max: 100, unit: "USD")
    Table("Monthly cost", columns: ["Option", "USD"], rows: [["Car", format(car, 2)], ["Public transport", format(transit, 2)]])
    Status(concat(cheaper, " saves ", format(difference, 2), " USD"), tone: "info")
  }
}
```

It leaves out insurance, wear and repairs, which make a car more expensive than it looks here.
