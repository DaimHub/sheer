# The pictures in the README

`python3 art.py art` draws two wallpapers, one with windows on it, and the icons of apps that do not exist. Then, for each picture:

```
sheer --render whole dark.png wall=art\dark.png icons=art\icons at=bar-both at=home@400,-96 at=start@980,-96 at=quick@1540,-96
sheer --render whole light.png light wall=art\light.png icons=art\icons at=bar-status at=calendar@330,-96 at=weather@750,-96 at=clips@1378,-96
sheer --render whole mail.png wall=art\dark.png icons=art\icons at=bar-both at=mail@490,-96 at=phone@1430,-96
sheer --render whole claude.png wall=art\dark.png icons=art\icons at=bar-isles at=claude@420,-96 at=memos@1160,-96
sheer --render whole windows.png wall=art\windows.png icons=art\icons at=bar-status
```

Everything on them is made up. They are kept as WebP with a quality of 90 in `docs/images`.
