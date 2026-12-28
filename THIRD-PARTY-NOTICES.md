# Third-Party Notices

MPets includes or links to the third-party components listed below. These
components are **not** owned by the MPets copyright holder and are **not**
covered by the MPets No-Resale License (see `LICENSE`). Each component is
licensed by its own authors under the license named here. Nothing in the MPets
license restricts any right you have under these licenses.

Where a component is offered under a choice of licenses, MPets uses it under
the license marked **(elected)**.

Last reviewed: [DATE] for MPets version [VERSION].

---

## 1. Rust libraries compiled into the executable

List generated from `cargo tree -e normal --target x86_64-pc-windows-msvc`.
Build-only tools (for example `autocfg`) are not shipped and are not listed.

| Component | Version | Offered under | Elected | Copyright notice |
|---|---|---|---|---|
| Rust standard library | toolchain | MIT OR Apache-2.0 | MIT | Copyright (c) The Rust Project Developers |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | MIT | Copyright (c) Jonas Schievink, oyvindln |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | MIT | Copyright (c) 2014 The Rust Project Developers |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | MIT | Copyright (c) 2019 Daniel "Lokathor" Gee |
| byteorder-lite | 0.1.0 | Unlicense OR MIT | MIT | Copyright (c) 2015 Andrew Gallant |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | MIT | Copyright (c) 2014 Alex Crichton |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 | MIT | Copyright (c) 2018 Sam Rijs, Alex Crichton and contributors |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 | MIT | Copyright (c) The image-rs Developers |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | MIT | Copyright (c) 2014-2026 Alex Crichton |
| image | 0.25.10 | MIT OR Apache-2.0 | MIT | Copyright (c) The image-rs Developers |
| image-webp | 0.2.5 | MIT OR Apache-2.0 | MIT | Copyright (c) The image-rs Developers |
| miniz_oxide | 0.8.9, 0.9.1 | MIT OR Zlib OR Apache-2.0 | MIT | Copyright (c) 2017 Frommi; portions Copyright 2013-2014 RAD Game Tools and Valve Software, Copyright 2010-2014 Rich Geldreich and Tenacious Software LLC |
| moxcms | 0.8.1 | BSD-3-Clause OR Apache-2.0 | BSD-3-Clause | Copyright (c) Radzivon Bartoshyk. All rights reserved. |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | MIT | Copyright (c) 2014 The Rust Project Developers |
| png | 0.18.1 | MIT OR Apache-2.0 | MIT | Copyright (c) 2015 nwin |
| pxfm | 0.1.30 | BSD-3-Clause OR Apache-2.0 | BSD-3-Clause | Copyright (c) Radzivon Bartoshyk. All rights reserved. |
| quick-error | 2.0.1 | MIT OR Apache-2.0 | MIT | Copyright (c) 2015 The quick-error Developers |
| simd-adler32 | 0.3.10 | MIT | MIT | Copyright (c) 2021 Marvin Countryman |
| windows-sys | 0.59.0 | MIT OR Apache-2.0 | MIT | Copyright (c) Microsoft Corporation |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 | MIT | Copyright (c) Microsoft Corporation |
| windows_x86_64_msvc | 0.52.6 | MIT OR Apache-2.0 | MIT | Copyright (c) Microsoft Corporation |
| zune-core | 0.5.4 | MIT OR Apache-2.0 OR Zlib | MIT | Copyright (c) zune-image developers |
| zune-jpeg | 0.5.15 | MIT OR Apache-2.0 OR Zlib | MIT | Copyright (c) zune-image developers |

The full license texts are reproduced in section 5.

---

## 2. Sound effects

All sound files in `assets/sounds/` are from **BigSoundBank.com** by Joseph
Sardin, dedicated to the public domain under **CC0 1.0 Universal**
(https://creativecommons.org/publicdomain/zero/1.0/). They were trimmed,
converted to mono 16-bit 22050 Hz and normalized for MPets.

The pig (`pig_oink_*.wav`) is cut from "Pig grunts.wav" by nomerodin1 on
Freesound (https://freesound.org/people/nomerodin1/sounds/652361/), also CC0 1.0.

The per-file list with the original BigSoundBank sound numbers and titles is
in `assets/sounds/CREDITS.txt`.

CC0 material is not restricted by the MPets license: anyone may use the
original BigSoundBank sounds under CC0.

---

## 3. Logos and trademarks

| File | Owner | Status |
|---|---|---|
| `assets/logos/logo-vietqr.png` | [OWNER OF VIETQR MARK] | Trademark of its owner. Used only to identify the payment method on the "About" screen. [CONFIRM PERMISSION OR USAGE GUIDELINES] |
| `assets/logos/logo-napas.png` | [OWNER OF NAPAS MARK] | Trademark of its owner. Used only to identify the payment network on the "About" screen. [CONFIRM PERMISSION OR USAGE GUIDELINES] |
| `assets/logos/logo-star.png` | [OWNER] | [DESCRIBE SOURCE AND PERMISSION] |

These marks are not licensed under the MPets license and remain the property of
their respective owners. Their presence does not imply endorsement of MPets.

---

## 4. Template for new components

Copy this block when you add a library, font, image, sound or code snippet:

```
### [Component name] [version]
- Source: [URL]
- Used for: [what MPets uses it for]
- Shipped in the executable/installer: [yes / no (build only)]
- License: [SPDX identifier, e.g. MIT]
- Elected license (if a choice is offered): [SPDX identifier]
- Copyright notice: [exact text from the component]
- Changes made by MPets: [none / describe]
- License text: [section 5 heading, or attach file]
```

---

## 5. License texts

### MIT License

Applies to the components marked MIT in section 1, each under its own
copyright notice listed there.

```
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### BSD 3-Clause License

Applies to `moxcms` and `pxfm`, Copyright (c) Radzivon Bartoshyk. All rights
reserved.

```
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### CC0 1.0 Universal

Applies to the sound files in `assets/sounds/`. Full legal code:
https://creativecommons.org/publicdomain/zero/1.0/legalcode
