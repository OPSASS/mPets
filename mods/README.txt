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

Thư mục nào không dùng thì bỏ đi. Tên thư mục mod dùng chữ tiếng Anh không dấu, ví dụ black-cat.
Mod mẫu: mods/examples/black-cat trong mã nguồn MPets.


THƯ MỤC MODS TRONG MÃ NGUỒN

  mods/templates/   Bản mẫu xuất từ hình đang vẽ bằng code, để vẽ đè.
    hands/          Tay, chân thú, tay cầm bó hoa (512x512).
    pets/           Bảng tư thế các nhân vật 2D, kèm poses.txt ghi thứ tự ô.
  mods/builtin/     Ảnh thay hình có sẵn, được gói vào mpets.exe mỗi lần build.
    hands/          Giống hands/ của một mod.
    pets/           Giống pets/ của một mod.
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
  Chọn một trong: cat, dog, rabbit, lizard, roach, man, woman.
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
- Bảng nhân vật thay cho quần áo, kiểu tóc chọn trong app. Thú đang mặc đồ thì vẫn dùng hình cũ.
- Nhiều mod cùng thay một file thì mod đứng trước theo thứ tự tên thư mục được dùng.
