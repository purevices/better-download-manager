# Trailer

The 29-second launch trailer in `../assets/trailer.mp4`, built with [Remotion](https://www.remotion.dev).

The score and sound effects are original: `scripts/make-audio.mjs` synthesises them from oscillators and noise, with the beat locked to the video's cuts. The screenshots in `public/` come from the app's browser preview at 2x with the demo data.

```bash
npm install
npm run dev                          # preview and edit in Remotion Studio
node scripts/make-audio.mjs          # regenerate public/audio/*.wav
npx remotion render Trailer out/trailer.mp4 --crf=16 --audio-bitrate=320k
npx remotion still Poster out/poster.png --scale=0.6667
```

The published file is loudness-normalised after rendering:

```bash
ffmpeg -i out/trailer.mp4 -c:v copy -af "loudnorm=I=-14:TP=-1:LRA=11" -ar 48000 -c:a aac -b:a 256k -movflags +faststart ../assets/trailer.mp4
```
