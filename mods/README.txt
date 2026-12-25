HƯỚNG DẪN LÀM MOD CHO MPETS

Mod nằm trong thư mục %APPDATA%\MPets\mods, mỗi mod là một thư mục. Trong menu Cài đặt > Mod:
- Bấm tên mod để bật hoặc tắt.
- "Nạp lại mod" để đọc lại sau khi sửa file.
- "Mở thư mục mod" để mở thư mục này.


CẤU TRÚC MỘT MOD

  my-mod/
    mod.txt         Tên mod và danh sách những gì mod thêm vào (xem bên dưới).
    characters/     Bảng tư thế của nhân vật mới.
    gestures/       Ảnh cử chỉ tay khổng lồ mới.
    items/          Ảnh đồ đạc mới.
    hands/          Ảnh thay tay khổng lồ có sẵn, tên file giống bản mẫu (hand_hi.png, paw_fist.png, flowers.png...).
    pets/           Bảng tư thế thay nhân vật có sẵn (cat.png, dog.png, man.png, woman.png...).
    items/          Ảnh đồ đạc mới, và ảnh thay đồ vật có sẵn, tên file giống bản mẫu (bowl_full.png, bed.png...).
                    Mỗi thư mục hands/, pets/, items/ có thể có thêm all.png và all.txt (ảnh tổng, xem bên dưới).

Thư mục nào không dùng thì bỏ đi. Tên thư mục mod dùng chữ tiếng Anh không dấu, ví dụ black-cat.
Mod mẫu: mods/examples/black-cat trong mã nguồn MPets.


THƯ MỤC MODS TRONG MÃ NGUỒN

  mods/templates/   Bản mẫu xuất từ hình đang vẽ bằng code, để vẽ đè.
    hands/          Tay, chân thú, tay cầm bó hoa (512x512).
    pets/           Bảng tư thế các nhân vật 2D, kèm poses.txt ghi thứ tự ô.
    items/          Đồ vật: bát ăn, bóng, cuộn len, thùng rác, WC, giường, bàn, bồn tắm, TV...
                    Mỗi thư mục có all.png gộp mọi bản mẫu của loại đó, all.txt ghi vị trí từng ô.
  mods/builtin/     Ảnh thay hình có sẵn, được gói vào mpets.exe mỗi lần build.
    hands/          Giống hands/ của một mod.
    pets/           Giống pets/ của một mod.
    items/          Giống items/ của một mod (chỉ phần thay đồ vật có sẵn).
  mods/examples/    Mod mẫu.


MOD.TXT

Dòng bắt đầu bằng # là ghi chú. Mỗi mục bắt đầu bằng một dòng trong ngoặc vuông.
id chỉ dùng chữ không dấu, số, - và _. Trong một mod, mỗi id không được trùng.
Đường dẫn file tính từ thư mục mod.

  name = Mèo đen
  author = Tên bạn

  # Nhân vật mới. Hiện trong Cài đặt > Nhân vật > Thú cưng.
  [character]
  id = black_cat
  name = Mèo đen
  base = cat
  sheet = characters/black_cat.png

  # Cử chỉ tay khổng lồ mới. Hiện trong menu Cử chỉ của pet và menu khay "Cử chỉ mod".
  [gesture]
  id = flag
  name = Vẫy cờ
  image = gestures/flag.png
  paw = gestures/flag_paw.png
  say = Cờ nè!

  # Đồ đạc mới. Bán trong Cửa hàng, mua xong thì đặt trên màn hình, kéo thả được.
  [item]
  id = potted_plant
  name = Cây xanh
  image = items/potted_plant.png
  price = 20


NHÂN VẬT [character]
- base: con vật hoặc người mà nhân vật bắt chước về cách đi lại, tiếng kêu, nhu cầu.
  Chọn một trong: cat, dog, rabbit, lizard, roach, snake, parrot, duck, man, woman.
- sheet: bảng 72 tư thế, 12 ô mỗi hàng, giống mods/templates/pets/<base>.png.
  Thứ tự ô xem trong mods/templates/pets/poses.txt. Ô để trống thì dùng tư thế của base.
- Vẽ pixel art, 1 điểm ảnh của file là 1 điểm ảnh của nhân vật. Nhân vật đứng sát đáy ô, căn giữa.
- Ô Reach và Leg vẽ cả tay (chân) đang giơ ra, app tự cắt đi để nối tay khổng lồ.
- Nhân vật mod chỉ hiện dạng 2D.

CỬ CHỈ [gesture]
- image: ảnh vuông, cùng bố cục với mods/templates/hands/hand_hi.png. Giữ cổ tay đúng chỗ như mẫu.
- paw: (không bắt buộc) ảnh cho thú cưng. Lông tô màu kem #F7E6D2, app tự đổi theo màu lông pet.
- say: (không bắt buộc) câu pet nói khi giơ tay.

ĐỒ ĐẠC [item]
- image: ảnh nền trong suốt. Ảnh nhỏ (tới 64 điểm ảnh) được phóng to theo cỡ pet, ảnh lớn giữ nguyên cỡ.
- price: giá bằng xu, mặc định 10.
- Trong cửa hàng: bấm để mua, bấm lần nữa để cất đi hoặc đặt lại.

THAY HÌNH CÓ SẴN
- hands/ và pets/ trong mod được dùng thay hình có sẵn khi mod đang bật.
- Tay khổng lồ: ảnh vuông cỡ nào cũng được, giữ cổ tay đúng chỗ như mẫu. Chân thú tô lông màu #F7E6D2.
- Bảng nhân vật thay cho quần áo, kiểu tóc chọn trong app. Phụ kiện (mũ, kính, vòng cổ, khăn, túi...) chọn
  hoặc mua trong app vẫn được vẽ đè lên bảng, app tự tìm chỗ đầu và cổ trong từng tư thế.
- Đồ vật: ảnh nền trong suốt, cùng cỡ với mẫu trong mods/templates/items, hoặc gấp 2, 3, 4... lần để vẽ chi tiết hơn.
  Ảnh khác tỉ lệ bị kéo giãn cho vừa khung của đồ vật. Vật lăn (bóng, len, xương, cà rốt) tự xoay theo.
  Ảnh có số cuối (tv_0.png, tv_1.png...) là các khung hình động hoặc trạng thái của cùng một đồ vật.
- Nhiều mod cùng thay một file thì mod đứng trước theo thứ tự tên thư mục được dùng.


ẢNH TỔNG all.png
Mỗi loại có một ảnh tổng riêng: hands/all.png, pets/all.png, items/all.png. Sửa một file cho cả loại,
hoặc sửa từng file lẻ.
- Chép all.png và all.txt của loại muốn đổi (ví dụ mods/templates/items/) vào thư mục cùng tên trong mod,
  vẽ đè lên ô muốn đổi rồi "Nạp lại mod".
- Ô vẽ lại được dùng thay file cùng tên. Ô giữ nguyên như mẫu thì app bỏ qua, dùng hình có sẵn.
- App tìm từng ô theo tọa độ ghi trong all.txt. Nếu vẽ lại all.png ở cỡ khác (phóng to, thu nhỏ cả ảnh),
  app tự co tọa độ theo tỉ lệ và dùng mọi ô.
- Muốn vẽ, xóa nền hay sửa khung từng ô ngay trong app: xem mục TRÌNH CHỈNH ẢNH bên dưới.
- Trong hands/all.png tay khổng lồ thu nhỏ còn 256x256, trong items/all.png đồ vật phóng to 4 lần.
  Muốn tay nét hơn thì vẽ file riêng.
- Dùng được cả hai cách cùng lúc: file lẻ được ưu tiên hơn ô trong all.png.


TRÌNH CHỈNH ẢNH
Menu Mod > "Chỉnh ảnh mod" mở trình chỉnh ảnh trong trình duyệt. Trang chỉ mở được từ máy này, khi MPets đang chạy.
- Các bộ Tay khổng lồ, Nhân vật, Đồ vật: chọn ô ở danh sách bên phải (Ctrl để chọn thêm, Shift để chọn một dãy).
  Khung vẽ chỉ hiện các ô đang chọn. Nét vẽ không lem sang ô khác.
- Công cụ: Kéo, Vùng (chép, dán, dời), Bút, Tẩy, Đổ màu, Hút màu, Khung ô (dời và đổi cỡ khung trong all.png).
  Ctrl+Z hoàn tác, Ctrl+Y làm lại.
- Xóa nền tự động: xóa nền trơn quanh hình trong các ô hoặc vùng đang chọn. Nhập ảnh vào ô cũng tự xóa nền.
- Xem trước: hình đang dùng và hình sau khi sửa, nhân vật có thể xem từng động tác.
- "+ Tạo mới": tạo nhân vật, cử chỉ tay hoặc đồ đạc mới, nằm trong bộ "Đồ tự tạo".
- "Lưu và áp dụng": lưu vào mod my-art (Ảnh của tôi) rồi MPets dựng lại hình ngay, không cần khởi động lại.
  Nhân vật vừa tạo thành pet đang dùng, đồ đạc vừa tạo đứng cạnh pet và có bán trong Cửa hàng.
