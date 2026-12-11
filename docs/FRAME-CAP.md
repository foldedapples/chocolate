# The frame-rate cap, and Unlimited

## What sets the ceiling

One thing paces frames in Chocolate: the **frame clock** in `crates/larp-gpu/src/frame.rs`.
The title waits for a "flip" event before each present, and that wait sleeps until the clock's
next tick. The clock's interval is the cap.

| Where a cap comes from | How it reaches the clock |
|---|---|
| `LARP_FRAME_RATE` (environment) | Wins over everything else. `launch.ps1` (the FULL zip's `series-s.cmd` / `series-x.cmd`) sets it from `options.ini`'s `frame_rate`; AmericasLauncher sets it only if you add it to the runner's environment. |
| `settings.ini` `frame_rate` (the F10 menu writes it) | Used when the variable is not set. **A new install gets `frame_rate=60` here**: the recommended settings write it on the first start on a card (`crates/larp-hle/src/settings/recommend.rs`, applied by auto-optimize). |
| The title's own setting | Used when neither is set. |

The value is written into the title's settings (`video.frameRateLimit`), the title asks for that
frame interval, and `larp_gpu::frame::set_cap` makes the clock tick at it.

So a steady 60 on a fast card is Chocolate's own default, not the display:

- **VSync is not involved.** Every present is `Present(0, ...)`: it never waits for the display's
  refresh. There is no VSync setting to turn off. The title's `sync_interval` setting only
  matters when the title's cap is 0, where it sets the interval the title asks for.
- **Tearing / VRR.** With tearing allowed (the default where Windows supports it) frames are
  shown as they come and a G-SYNC/FreeSync display follows them. With `LARP_NO_TEARING=1`, or
  when the swap chain is larger than the monitor, rendering is still not held back, but the
  compositor shows at most one frame a refresh, so the *displayed* rate stops at the refresh
  rate.
- **A driver cap** (NVIDIA Control Panel "Max Frame Rate", RTSS, a launcher's limiter) is outside
  Chocolate and would still hold frames back. Check those if Unlimited changes nothing.
- **The scene itself.** GPU use at 100% while capped at 60 means the card needs about all of
  16.7 ms for a frame at those settings. Removing the cap then gains little; only less work per
  frame (resolution, upscaler quality, ray tracing) or a faster renderer does.

The log says which of these it is. Each time the cap or its source changes, one line:

```
frame cap      60 frames a second (16.67 ms a frame); from settings.ini frame_rate=60 (F10 writes it); presents do not wait for the display (sync interval 0, tearing allowed: VRR follows the frame rate)
```

## Unlimited

`frame_rate` takes `30`, `40`, `60`, `120` and **`unlimited`**:

| Route | How |
|---|---|
| In the game | F10, Picture, Frame-rate cap: unlimited (takes effect at once). Also F11, Settings. |
| `settings.ini` | `frame_rate=unlimited` |
| FULL zip (`options.ini`) | `frame_rate=unlimited` |
| AmericasLauncher / any launcher | environment variable `LARP_FRAME_RATE=unlimited` |

With Unlimited:

- The waits that begin and end a frame do not sleep. Frames are held back only by the title's own
  work, the present, and the queue of command lists the card has not finished (at most 256
  lists in flight, `LATE_MOST` in `host.rs`, as before): the queue cannot grow without bound.
- The title's settings get a cap of 1000, so its game clock's smallest step is 1 ms and
  simulation deltas stay the real frame times.
- The display's refresh event stays on a 60 Hz clock, so anything in the title that counts
  refreshes still counts time.
- A minimized window is held to 30 frames a second, so the card is not run flat out for
  nothing.
- Nothing spins: an uncapped wait returns, it does not loop.

Numeric values keep working as before (`LARP_FRAME_RATE=90`), and the default stays 60.
`1000` is the same as `unlimited`.

Frame generation is separate (F10's frame generation, off by default). Unlimited is about
rendered frames; measure it with frame generation off.

## Status

| | |
|---|---|
| Windows type-check, unit tests of the clock and of the setting's parsing | done |
| The cap removed in the game; rendered FPS past 60 with headroom | **pending: not run in GTA VI yet** |
| Cutscene timing, audio sync and input delay uncapped | **pending** |
| GPU time per frame, and any renderer change to lower it | **pending: needs traces from a real run; nothing in the renderer was changed** |

## Measure it (RTX 5070 Ti PC)

PresentMon 2.x console: <https://github.com/GameTechDev/PresentMon/releases>. Same save, same
route, same resolution and preset, frame generation off. Three routes: `city-drive`,
`camera-turns` (stand still downtown, turn the camera steadily), `gpu-heavy` (night, rain,
dense lights).

```powershell
cd C:\src\chocolate
git pull
cargo +stable build --release --workspace
$game = 'E:\Games\Grand Theft Auto VI\game_scarlett_master.exe'
$exe  = 'C:\src\chocolate\target\release\chocolate.exe'
$pm   = 'C:\Tools\PresentMon.exe'

foreach ($route in 'city-drive', 'camera-turns', 'gpu-heavy') {
  # At 60: is the card at its limit, or waiting?
  .\tools\bench\bench.ps1 -Runner cap60 -RunnerExe $exe -GameExe $game -Route $route `
      -Runs 3 -Seconds 90 -PresentMon $pm -Env @{ LARP_FRAME_RATE = '60' }
  # Uncapped: what the card can render.
  .\tools\bench\bench.ps1 -Runner unlimited -RunnerExe $exe -GameExe $game -Route $route `
      -Runs 3 -Seconds 90 -PresentMon $pm -Env @{ LARP_FRAME_RATE = 'unlimited' }
}
```

Old build against new, alternating (build the commit before this change into another folder
first, for example `git worktree add ..\chocolate-old d8fe04a1`):

```powershell
.\tools\bench\ab.ps1 -AExe C:\src\chocolate-old\target\release\chocolate.exe -ALabel old `
    -BExe $exe -BLabel new -GameExe $game -Route city-drive -Rounds 3 -Seconds 90 `
    -PresentMon $pm -Env @{ LARP_FRAME_RATE = '60' }
```

Read from `summary.csv` / `ab-medians.csv`: average FPS, 1% low, p99 frame time, GPU busy
(p50/p99, the GPU's milliseconds per frame), CPU busy, peak RAM and VRAM. And from the log
(`play.log`): the `frame cap` line.

- At 60 with **GPU busy near 16 ms**: the card is the limit. Unlimited will add little; send the
  numbers and the F9 panel's GPU line, and the next step is profiling passes.
- At 60 with **GPU busy well under 16 ms**: the cap was the limit. Unlimited should render past
  60; compare p99 and listen for audio crackle.
