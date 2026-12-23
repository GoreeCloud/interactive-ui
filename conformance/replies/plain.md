Water boils at 100 °C at sea level, and at about 90 °C at 3,000 m, because the air pressure is lower there.

In code, that is roughly:

```python
def boiling_point(height_m):
    return 100 - height_m / 300
```
