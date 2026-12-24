# flux-color

A color, four channels from 0 to 1, read from and
written as `#rrggbbaa`, or made of three bytes as a program names
one (`from_rgb`) and given back as three (`to_rgb`: each channel
as its nearest byte, and how opaque it is left out). It depends
on `flux-math`. Themes use it.
The draw list uses it. A theme does not depend on the draw list.
