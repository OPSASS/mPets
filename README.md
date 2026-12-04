# MPets

Pet nổi trên màn hình Windows, viết bằng Rust + Win32 thuần (không engine, không GPU).

## Chạy

```
cargo run --release
```

File chạy: `target/release/mpets.exe`. Chỉ một phiên chạy cùng lúc.

## Tạo pet lần đầu

Lần mở đầu tiên hiện cửa sổ tạo pet (phong cách pixel, có logo, nút ◀ ▶ để chọn, gõ trực tiếp để sửa tên): tên, loại (người / mèo / nhân vật từ ảnh), giới tính, kiểu tóc, màu tóc, trang phục, mũ/nơ, phụ kiện, kính, tính cách, **pet gọi bạn là** (bạn, chủ nhân, cậu, anh, chị, sếp, boss hoặc tự gõ) và **pet tự xưng là** (mình, em, tớ, tôi hoặc tự gõ). Có hình xem trước đang vẫy tay. Xong thì pet rơi xuống màn hình, vẫy chào và tự giới thiệu. Lưu lại, không hỏi lại lần sau; đổi bất cứ lúc nào ở Cài đặt → Hồ sơ pet. Cấu hình cũ (chỉ số, nhân vật từ ảnh...) được giữ nguyên.

## Trò chuyện

Không có cửa sổ chat riêng: mọi lời nói là bong bóng trên đầu pet (trắng) và của bạn (xanh), đi theo pet và không bị cắt ở mép màn hình.

- Pet tự bắt chuyện: chào theo giờ, hỏi thăm, kể chuyện, kể chuyện cười, rủ chơi, than đói / bẩn / buồn ngủ, nhắc nghỉ mắt khi bạn dùng máy lâu, nhắc uống nước, nhắc đi ngủ khi khuya; nói khi làm xong việc, khen món ngon, thắng/thua game... Tần suất chỉnh ở Cài đặt → Trò chuyện.
- Bạn nói với pet: bấm vào bong bóng của pet, hoặc chuột phải pet → bong bóng Trò chuyện. Gõ thẳng vào bong bóng xanh cạnh pet (bong bóng to dần theo nội dung), tối đa 250 ký tự, có bộ đếm, Enter để gửi, Esc để đóng, Ctrl+V để dán.
- Chỉ pet người biết nói. Thú cưng chỉ "Meo~", "Meoww", "Meow meow!"... ngẫu nhiên theo tâm trạng.
- Pet hiểu các câu thường gặp (có dấu hoặc không dấu): chào hỏi, hỏi tên, hỏi giờ / ngày, hỏi đang làm gì, khen, nói thương, chê, cảm ơn, tạm biệt, tâm sự buồn mệt, nhờ kể chuyện, trả lời có/không cho câu pet vừa hỏi, và **sai việc**: "đi ngủ đi", "đi tắm", "ăn đi", "làm việc", "tập yoga", "chơi game", "làm đẹp", "thay đồ", "ném bóng", "ngồi xuống"...
- Hiểu cảm xúc qua chữ và biểu tượng ("huhu", "hic", ":(", "T_T", "haha", ":D", "=))", "bực quá", "mệt quá"...): pet hỏi lại "sao vậy?" rồi đáp theo điều bạn kể (công việc, học hành, gia đình, tình cảm...). Nhớ tên bạn nếu bạn nói "tên tôi là ...".
- Chỉ câu hỏi cần thông tin (thời tiết, tin tức, giá vàng, tỷ giá, "... là gì", "ở đâu", cách làm...): pet nói "Đợi mình tìm hiểu một chút nhé!", làm động tác suy nghĩ và mở trình duyệt tìm đúng câu đó. Câu lạ khác thì pet trò chuyện tiếp, không mở web.
- Mọi câu dùng đúng cách xưng hô đã chọn ("Chủ nhân ơi, ...", "Anh ơi, em ...") và có chút giọng riêng theo tính cách.

## Người nam / nữ

- Mặc định nam thích thể thao, game, chơi bóng; nữ thích làm đẹp. Đây chỉ là xu hướng, tính cách vẫn chọn tự do.
- **Làm đẹp** (nữ): bàn trang điểm, gương có đèn, son, nước hoa, phấn, lược. Ngắm gương, chải tóc, buộc tóc, thoa son, đánh phấn, xịt nước hoa, chụp selfie, tạo dáng; có thể thay đồ mới. Nam thì **chỉnh trang** nhanh tại chỗ.
- Được khen (bấm bong bóng Khen hoặc gõ lời khen): ngại ngùng, đỏ mặt, thân thiết hơn. Bị chê: buồn.
- **Bị bỏ mặc lâu** (Cài đặt → Buồn khi bị bỏ mặc: Tắt / Chỉ buồn / Buồn và có thể khóc): chờ đợi nhìn theo con trỏ → chống cằm thở dài → buồn, rủ chơi → khóc thút thít một lúc rồi thôi (không khóc liên tục, lâu mới khóc lại). Khi bạn quay lại máy hoặc chạm vào pet: ngạc nhiên, lau nước mắt, vui mừng chạy lại.
- **Trang phục** (nhân vật người dựng sẵn): 3 kiểu tóc, 5 màu tóc, 7 bộ đồ (thường ngày, thể thao, áo khoác, công sở, váy, đầm, áo len), mũ lưỡi trai, mũ len, nơ, kẹp tóc, kính, vòng cổ, túi xách, hoa tai. Bật "Tự thay trang phục" để pet tự đổi đồ.

## Nhân vật

Chuột phải pet → Cài đặt:

- **Mèo**: thú cưng mặc định.
- **Người**: nhân vật người mặc định.
- **Tạo nhân vật từ ảnh...**: ảnh thú cưng hoặc ảnh người toàn thân. App tự tách nền và tự sinh mọi tư thế (ảnh người: tự tìm vai, tay để giơ tay, vẫy, gõ phím, gội đầu, nâng tạ...); ảnh cao gầy được đoán là người (đổi được trong menu).
- **Tính cách**: Lười biếng, Năng động, Tinh nghịch, Nhút nhát, Bám người, Kiêu kỳ. Lần chạy đầu được chọn ngẫu nhiên; ảnh hưởng tần suất hành vi và cách phản ứng.

Người và thú có hệ thống hoạt động riêng. Mỗi hoạt động dựng một khu vực đồ vật trên màn hình (lớp sau và lớp trước pet), pet tự đi tới, làm từng bước (vào, làm, kết thúc) rồi dọn đi. Kéo pet đi giữa chừng là huỷ hoạt động.

### Người (chuột phải → Chăm sóc / Chơi)

| Hoạt động | Diễn ra |
|---|---|
| Làm việc | Bàn, ghế, laptop, đèn bàn, sách, cốc. Gõ phím, rê chuột, nhìn màn hình, suy nghĩ, vươn vai, ngáp, uống nước, mệt thì ngủ gật, đôi khi làm đổ cốc. Kiếm xu. Bấm vào pet: giật mình hoặc quay sang vẫy |
| Ăn | Bàn ăn, ghế, đĩa thức ăn (vơi dần), bát canh, cốc, đũa. Gắp, nhai, uống; có món thích, có món không thích. Tốn xu |
| Tắm | Bồn tắm có bọt, rèm trong mờ kéo lại; kỳ cọ, gội đầu, rửa mặt, nghịch nước; xong mở rèm bước ra sạch bóng |
| Đi ngủ | Giường, tủ đầu giường, đèn ngủ, đồng hồ. Leo lên, nằm, kéo chăn; đèn tự tắt, màn hình tối dần quanh giường (tối hơn khi bạn không dùng máy). Bấm đèn ngủ hoặc bấm pet: sáng dần, pet dụi mắt, ngáp, vươn vai rồi dậy |
| Tập thể dục | Yoga, chạy tại chỗ, nhảy dây, nâng tạ, squat, giãn cơ, aerobic, đạp xe; mỗi môn có dụng cụ và động tác riêng. Đổ mồ hôi, uống nước, nghỉ |
| Chơi game | TV, ghế lười, tay cầm; tự chơi, mừng khi thắng, cáu khi thua. Chơi cùng bạn: minigame bên dưới |

### Thú cưng

| Hoạt động | Diễn ra |
|---|---|
| Ngủ | Ổ nằm riêng; đi vào, xoay vòng, cuộn tròn, thở đều, bong bóng giấc mơ. Chạm vào: dậy từ từ |
| Ăn | Bát rơi xuống từ chỗ con trỏ. Kéo pet tới bát, hoặc chờ một lúc pet tự đi tới. Ăn xong liếm mép |
| Tắm | Bẩn dần theo thời gian, quá bẩn thì có vệt bốc mùi. Chọn Tắm: chậu nước hiện ra, kéo pet vào chậu, rê chuột qua lại trên pet để kỳ cọ. Pet có thể lắc, té nước, nhảy trốn ra (kéo lại vào). Xong: lấp lánh, lắc người văng nước |
| Đi vệ sinh | Để lại phân rồi cào cào; để lâu phân bốc mùi, ruồi bay. Kéo vào thùng rác; tay "bốc mùi" 10 giây |
| Tự chơi | Cuộn len, bóng, chuột đồ chơi, tha con trỏ (bản sao) đi, nằm đè lên con trỏ, ngồi nhìn con trỏ, chạy theo con trỏ, chơi mệt thì lăn ra ngủ |

## Tương tác

| Hành động | Kết quả |
|---|---|
| Chuột phải pet | Menu bong bóng + 3 cung chỉ số (No, Sạch, Vui) quanh pet |
| Kéo thả nhẹ tay | Pet ở lại đúng chỗ thả (trên khung cửa sổ, mép cửa sổ, cạnh cửa sổ hoặc giữa màn hình) |
| Ném mạnh | Pet bay theo đà rồi rơi xuống |
| Rê chuột lên pet / bấm vào pet | Pet vui, thả tim |
| Vuốt (rê qua lại) đầu, cằm, lưng | Nhắm mắt thích thú, gừ gừ |
| Vuốt bụng | Thú thân thiết thì nằm ngửa; chưa thân thì cáu. Người thì cười |
| Chạm đuôi / bấm liên tục | Giật mình, khó chịu, bỏ đi |
| Kéo phân vào thùng rác | Dọn phân; con trỏ "bốc mùi" có ruồi bay quanh một lúc |
| Con trỏ đứng yên gần pet | Pet vờn con trỏ |

Pet tự đi lại: đi bộ, nhảy giữa các cửa sổ, leo cạnh cửa sổ và mép màn hình, đứng trên khung cửa sổ và đi theo khi cửa sổ di chuyển.

Khi user để yên, pet tự sống: đi dạo nhiều tốc độ, chạy rồi dừng đột ngột, ngáp, vươn vai, vẫy chào, nhìn thẳng vào bạn, mang quà tới (bấm để nhận), tiến lại gần con trỏ xin chơi.

Nghịch giao diện (chỉ là lớp phủ, không đụng tới app thật, không chặn thao tác, không tự bấm hay gõ thay bạn): đẩy chữ/icon sang chỗ khác, tha đi rồi quăng, hất tung lên, xoay vòng, lắc lư, làm nghiêng, cào xước, nằm đè lên. Phần bị dời nằm nguyên ở đó; kéo về chỗ cũ (hoặc bấm vào) là khôi phục. Chuyển sang cửa sổ khác hoặc nội dung bên dưới đổi thì mọi hiệu ứng tự xoá.

Con trỏ chuột: pet nhìn theo, đuổi theo, gạt, tha, ném một **bản sao** của con trỏ; con trỏ thật không bao giờ bị di chuyển. Mỗi lần đuổi/bắt chuột tối đa 10 giây, sau đó nghỉ một lúc mới chơi lại.

Hành vi do "bộ não" chọn theo: tính cách, cảm xúc (vui, buồn, giận, buồn ngủ, tò mò, phấn khích, chán), năng lượng, độ thân thiết, nhu cầu (đói, bẩn), thời gian bạn bỏ mặc và những việc vừa làm (tránh lặp lại).

Chỉ số: đói lâu thì ngậm bát đi xin ăn, đói lả/bẩn lâu thì thành "ăn xin" rách rưới; tâm trạng thấp thì giận và có thể chộp bản sao con trỏ chạy đi.

Âm thanh (tắt mặc định): Cài đặt → Âm thanh để bật và chọn âm lượng. Âm thật từ file WAV (CC0, BigSoundBank.com, xem `assets/sounds/CREDITS.txt`), nhúng sẵn trong file exe. Mỗi giọng (chó sủa, mèo kêu, rừ rừ, người huýt sáo, cười, ngáy...) được cắt từ **một bản ghi duy nhất** nên pet luôn nghe như cùng một con; âm liên tục (rừ rừ khi vuốt, ngáy, nhai) là đoạn lặp liền mạch 6-8 giây. Cùng một tiếng không chồng lên nhau khi tiếng trước chưa dứt.

## Minigame (nhân vật người)

Chuột phải → Chơi cùng:

- **Đánh cầu**: lưới giữa đáy màn hình, con trỏ là vợt, pet đánh bên phải. Ai được 5 điểm trước thắng.
- **Xếp hình** và **Bắn máy bay**: máy chơi game mini cạnh pet. Pet tự chơi; bấm phím mũi tên / Space / WASD để giành quyền điều khiển, bỏ tay 3 giây pet chơi tiếp. Esc để thoát.

Pet thắng thì nhảy cẫng kèm cúp, thua thì nằm dỗi khóc.

## Cài đặt khác

Mức tự sinh hoạt (ít / vừa / nhiều), giờ ngủ và giờ thức (pet tự lên giường theo giờ), khởi động cùng Windows (bật mặc định, chỉ cho người dùng hiện tại).

## Cập nhật

- App tự kiểm tra phiên bản mới trên [GitHub Releases](https://github.com/OPSASS/mPets/releases) khoảng 90 giây sau khi mở, rồi mỗi ngày một lần (tắt ở Cài đặt → Cập nhật → Tự kiểm tra mỗi ngày). Chỉ gọi API công khai của GitHub, không gửi thông tin gì của bạn.
- Có bản mới: Windows hiện thông báo (pet người cũng nhắc). Chọn Cài đặt → Cập nhật → Cập nhật ngay: app tải `mpets.exe`, đối chiếu SHA-256 với `mpets.exe.sha256`, thay file chạy rồi tự khởi động lại. File không khớp checksum thì huỷ, giữ nguyên bản cũ.
- Thư mục chứa app phải ghi được (ví dụ trong thư mục người dùng). Nếu không, app báo lỗi và đưa link tải thủ công.

### Phát hành bản mới

1. Tăng `version` trong `Cargo.toml` (ví dụ `0.2.0`), commit.
2. Tạo và push tag trùng phiên bản: `git tag v0.2.0 && git push origin v0.2.0`.
3. Workflow `.github/workflows/release.yml` tự build, chạy test và đăng Release gồm `mpets.exe`, `mpets.exe.sha256`, `MPets-v0.2.0-win-x64.zip` (kèm LICENSE, THIRD-PARTY-NOTICES, README) và `SHA256SUMS.txt`.

Tag dạng `v0.3.0-beta` được app bỏ qua (không tự cập nhật lên bản thử nghiệm).

## Hiệu năng

- ~0.1-0.3% CPU, vài MB RAM khi pet hoạt động bình thường.
- Chỉ vẽ lại khi khung hình đổi; tần suất cập nhật theo trạng thái (5 Hz khi ngủ, 60 Hz khi bay/kéo/chơi game).
- Đồ vật của mỗi khu vực gộp thành 2 cửa sổ (sau và trước pet), chỉ vẽ lại khi trạng thái đổi.
- Chế độ ban đêm dùng một cửa sổ đen trong mờ có lỗ khoét, không vẽ lại từng khung hình; không đổi độ sáng thật của màn hình.
- Âm thanh là file WAV ngắn (mono 22 kHz, tổng khoảng 8 MB) nhúng trong exe; chỉ nạp khi phát lần đầu.
- Tự ẩn khi có ứng dụng toàn màn hình.
- Xử lý ảnh và quét màn hình chỉ chạy khi cần, trên vùng nhỏ.

## Cấu trúc

| File | Vai trò |
|---|---|
| `src/main.rs` | Vòng lặp chính, menu, lớp phủ, thứ tự cửa sổ, chế độ đêm, minigame |
| `src/pet.rs` | Máy trạng thái, vật lý, chạm/vuốt, con trỏ, chọn hành vi |
| `src/pet/human.rs` | Hoạt động của người: làm việc, ăn, tắm, ngủ, tập, chơi game |
| `src/pet/animal.rs` | Hoạt động của thú: ăn bát, tắm chậu, ổ ngủ, tự chơi, nghịch giao diện |
| `src/brain.rs` | Tính cách, cảm xúc, năng lượng, độ thân thiết, chọn hành vi |
| `src/talk.rs` | Câu thoại theo chủ đề, xưng hô, hiểu câu của người dùng |
| `src/speech.rs` | Bong bóng thoại và ô nhập liệu cạnh pet |
| `src/setup.rs` | Hộp thoại tạo pet / hồ sơ pet |
| `src/look.rs` | Ngoại hình nhân vật người: tóc, quần áo, phụ kiện |
| `src/scene.rs` | Khu vực đồ vật (bàn, giường, bồn tắm...) và dụng cụ đi theo pet |
| `src/night.rs` | Lớp tối ban đêm và vùng sáng quanh giường |
| `src/sound.rs` | Bộ trộn âm thanh, chọn clip theo giọng |
| `src/update.rs` | Kiểm tra, tải và cài bản mới từ GitHub Releases |
| `src/about.rs` | Màn Giới thiệu và trang Giấy phép |
| `src/needs.rs` | Chỉ số đói / bẩn / tâm trạng / xu |
| `src/character.rs` | Frame, mèo và người mặc định, sinh tư thế từ ảnh |
| `src/builder.rs` | Tách nền ảnh |
| `src/props.rs` | Bát, bóng, cuộn len, laptop, WC, phân, thùng rác |
| `src/mischief.rs` | Tách chữ/icon từ màn hình để pet nghịch |
| `src/bubble.rs` | Menu bong bóng và cung chỉ số |
| `src/games.rs` | Đánh cầu, xếp hình, bắn máy bay |
| `src/world.rs` | Mép đứng, tường leo của cửa sổ và màn hình |
| `src/win.rs` | Win32: cửa sổ layered, khay, menu, hẹn giờ |

## Phát triển

```
cargo test
MPETS_PREVIEW=<thư mục> cargo test preview -- --ignored   # ảnh xem trước nhân vật, menu, game, khu vực đồ vật, bong bóng
MPETS_VDESK=<thư mục> cargo test vdesk -- --ignored      # desktop giả lập: chạy mọi nhân vật qua mọi hoạt động, xuất ảnh từng khung và report.txt liệt kê lỗi
MPETS_LOG=<file> target/release/mpets.exe         # log trạng thái mỗi giây
MPETS_FAST=60 target/release/mpets.exe            # chỉ số chạy nhanh gấp 60 lần
```

Kaspersky có thể xoá file test/exe mới build (app chụp màn hình và điều khiển con trỏ); nếu vậy hãy thêm thư mục dự án vào danh sách loại trừ.

## License

MPets is **source-available**, free to use, and **not for resale**. It is released under the
[MPets No-Resale License](LICENSE). This is a custom license: it is not MIT, Apache 2.0 or GPL,
and it is not an OSI-approved open source license.

**You may, free of charge:**

- Download MPets from this repository and its GitHub Releases.
- Install and use it on any number of devices for personal use.
- Install and use it inside a company or organization for its internal operations,
  including on work computers of for-profit businesses.
- Read, study and modify the source code for your own use.
- Share unmodified copies or modified versions **for free**, if you keep the `LICENSE`,
  `THIRD-PARTY-NOTICES.md` and all copyright notices, and link back to this repository.
  Modified versions must say clearly that they are modified and not official.

**You may not, without a written commercial license:**

- Sell or resell MPets, or charge for downloading, installing, activating or accessing it.
- Put downloads behind a paywall, paid membership, forced ads or monetized links.
- Include MPets in a paid product, bundle, device or service.
- Sell or commercially distribute a modified version.
- Remove copyright notices, claim authorship, or present a fork as the official MPets.

Third-party libraries, sounds and logos keep their own licenses; see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

**Commercial license:** for resale, bundling, paid distribution or any other use not allowed
above, contact [CONTACT EMAIL].

## Tác giả

Tạo bởi [MinhPN](https://github.com/OPSASS).

## Buy me a coffee

Nếu bạn thấy MPets dễ thương, mời mình một ly cà phê nhé ☕

<img src="assets/buy-me-a-coffee.jpg" alt="Buy me a coffee - VietQR" width="280">
