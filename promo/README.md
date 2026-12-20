# CapyCat promo video

**Українською.** Сцени промо-відео (62 с, 1920×1080, 60 к/с) у стилі презентацій Apple. Тваринок малює справжній рушій програми, музика синтезується скриптом.

**English.** Scenes for the 62 s promo video (1920×1080, 60 fps). The pets are drawn by the app's own renderer, the soundtrack is synthesized.

```sh
# 1. Pet clips (PNG frames + meta.json) from the real Pet brain and renderer
cargo run --release --example promo_clips -- promo/clips
cargo run --release --example gen_icon -- iconset promo/icon
# 2. Soundtrack (numpy + scipy)
python3 promo/music.py promo/clips promo/music.wav
# 3. Frames: serve this folder, then capture with Playwright
(cd promo && python3 -m http.server 8765 --bind 127.0.0.1 &)
node promo/capture.js promo/frames 0 3720
# 4. Encode
ffmpeg -framerate 60 -i promo/frames/%05d.jpg -i promo/music.wav \
  -c:v libx264 -preset slow -crf 18 -pix_fmt yuv420p -c:a aac -b:a 256k \
  -shortest -movflags +faststart CapyCat-promo.mp4
```

Open `http://127.0.0.1:8765/index.html` to play the video live, or `?t=12.5` to see one frame.
