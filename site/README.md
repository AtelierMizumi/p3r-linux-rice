# Showcase page

Plain files, no build step. Serve this folder:

```bash
python3 -m http.server --directory site
```

`?hour=0` to `?hour=23` opens the page at that hour. The films and pictures are recordings of the running desktop in a
nested session; names, networks and appointments in them are made up. No sound, because the sounds belong to the game.
`hours.js` repeats the hours and names of `shell/p3r-shell/Hud.js`: change both together.

The page is live at https://p3r.minhthuan.dev. Its owner publishes it with `npx wrangler deploy` in this folder.
