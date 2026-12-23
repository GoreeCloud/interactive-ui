You need about **one litre for every 10 m²**, times the number of coats.

```iui
interface PaintCalculator version "1.0" {
  state {
    width: number = 4
    length_m: number = 5
    height: number = 2.5
    openings: number = 4
    coats: integer = 2
    ceiling: boolean = false
  }
  computed {
    walls = 2 * (width + length_m) * height
    area = max(0, walls + (ceiling ? width * length_m : 0) - openings)
    litres = area * coats / 10
    cans = ceil(litres / 2.5)
  }
  view {
    Section("Room") {
      Row {
        NumberInput("Width", bind: width, min: 0.5, max: 50, unit: "m")
        NumberInput("Length", bind: length_m, min: 0.5, max: 50, unit: "m")
        NumberInput("Height", bind: height, min: 1, max: 10, unit: "m")
      }
      NumberInput("Doors and windows", bind: openings, min: 0, max: 100, unit: "m²")
      Switch("Paint the ceiling too", bind: ceiling)
      Slider("Coats", bind: coats, min: 1, max: 4)
    }
    Section("You need") {
      Metric("Paint", format(litres, 1), unit: "litres")
      Metric("2.5-litre cans", cans)
    }
  }
}
```

Rough or dark walls can take more, so check the coverage printed on your can.
