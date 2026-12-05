# 3D Tetris

![3D Tetris](screenshot.png)

A 3D take on the stacking classic: pieces fall through an 8×8×16 well and full
horizontal layers vaporize. Built with Rust and miniquad (OpenGL 3.3), no
engine, no ECS, no asset files — every cube, sound and star is generated in
code.

> Built with Qwen4 35B-A3B in a single session, about an hour.

## Features

- **Campaign** — 12 missions with story cards, distinct objectives (clear
  layers, score, survive, perfect clear, combo chains, back-to-back) and
  per-mission rules: hold sealed, surges on/off, gravity ramps, pentacubes,
  stone obstacles. New Game+ loops after the ending raise the heat.
- **Endless & Daily** — classic endless mode, plus a date-seeded daily
  challenge with its own persisted best score.
- **Modern mechanics** — hold piece, 3-piece queue, combos with an 8-second
  window, back-to-back bonuses, perfect-clear detection, surge rows that
  raise garbage from the floor.
- **Generative soundtrack** — composed A/B themes over a cadential
  progression, voice-led pads, comp strums, toms, fills, breaks and risers;
  arrangement layers unlock as levels rise.
- **Procedural audio** — every sound effect is synthesized at 48 kHz through
  cpal/WASAPI; no samples.
- **Presentation** — bloom, SSAA, particles, screen shake, per-mission sky
  palettes, lock pops, clear vaporize, score popups, rotation tweens,
  cinematic camera dollies, attract-mode bot on the title screen.
- **Persistence** — career stats, top-5 leaderboard, campaign progress,
  daily bests and an eight-row options menu, all saved to `%APPDATA%`.
- **Tests** — 45 unit tests covering game logic, campaign data, save
  round-trips, input edges and offline waveform checks for the music.

## Controls

### Keyboard
| Key | Action |
| --- | --- |
| A/D or ←/→ | move left / right (camera-relative) |
| W/S or ↑/↓ | move forward / back (camera-relative) |
| Q/E | spin (yaw) |
| R/F | tilt (pitch) |
| T/G | roll |
| Space | hard drop |
| Shift | soft drop |
| C | hold piece |
| P | pause |
| M | mute |
| Esc | back / quit |

### Gamepad (XInput)
| Control | Action |
| --- | --- |
| Left stick | move, camera-relative, analog repeat |
| Right stick | orbit camera |
| Left / right trigger | zoom out / in |
| A | hard drop |
| B | hold piece |
| X / Y | tilt, relative to viewport |
| LB / RB | in-screen spin about the viewport normal |
| D-pad | move (hold to glide) |
| Start | pause |
| Back | back |

### Mouse
| Control | Action |
| --- | --- |
| Left drag | orbit camera |
| Wheel | smooth zoom |
| Left click | confirm on menus and cards |
| Right click | hold piece |

All movement and rotation are resolved relative to the camera, so controls
mean what they look like wherever you orbit. Options include screen shake,
music, SFX volume, surge rows, high contrast, reduce motion, ghost opacity
and a stick-Y invert for controllers that report the axis the other way.

## Build & run

Requires a Rust toolchain with the 2024 edition (1.85+).

```
cargo run          # play
cargo test         # 45 unit tests
```

Windows only for the gamepad path (XInput is loaded at runtime from
`xinput1_4.dll`, falling back to `xinput9_1_0.dll`); the game itself runs
anywhere miniquad does. Audio output uses WASAPI through cpal and degrades
silently if no device is present.

## Credits

Built with Qwen4 35B-A3B in a single session, about an hour.