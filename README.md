# MPets

Thú cưng nhỏ sống ngay trên màn hình Windows của bạn. Pet đi lại, leo trèo trên các cửa sổ, ăn, ngủ, tắm, chơi đùa, trò chuyện với bạn và thỉnh thoảng nghịch ngợm một chút. App nhẹ, gần như không tốn tài nguyên máy.

## Tải và cài đặt

Tải `mpets.exe` mới nhất ở [trang tải MPets](https://mpets.pages.dev/) rồi mở lên là dùng, không cần cài đặt. Nên đặt file trong thư mục của bạn (ví dụ Tài liệu) để app tự cập nhật được.

### macOS

Bản macOS đang thử nghiệm, chạy trên macOS 11 trở lên. Có hai bản: một cho máy chip Apple (M1 trở lên) và một cho máy chip Intel. Không rõ máy mình dùng chip gì thì bấm vào biểu tượng Apple ở góc trái màn hình, chọn **Giới thiệu về máy Mac này** và xem dòng **Chip** hoặc **Bộ xử lý**.

Trong lúc chờ bản chính thức lên trang tải, bạn tải bản thử nghiệm [MPets-v0.5.3-macos.zip ở Google Drive](https://drive.google.com/file/d/1WCvAC2cXvi8OSTNEWceSEoSYF2reWjkO/view?usp=sharing). Bản này chạy trên cả máy chip Apple lẫn chip Intel. Sau khi tải, làm từ bước giải nén ở dưới.

1. Mở [trang tải MPets](https://mpets.pages.dev/) trên máy Mac và tải file zip đúng loại chip (hoặc tải `MPets-vX.Y.Z-macos-arm64.zip` cho chip Apple, `MPets-vX.Y.Z-macos-x64.zip` cho chip Intel ở [trang phát hành](https://github.com/OPSASS/mPets/releases)), giải nén rồi kéo **MPets** vào thư mục **Ứng dụng** (Applications).
2. Lần đầu mở, nếu macOS báo không mở được vì không xác minh được nhà phát triển: vào **Cài đặt hệ thống > Quyền riêng tư & Bảo mật**, kéo xuống dưới và bấm **Vẫn mở** (macOS 15 trở lên không còn cách bấm chuột phải > **Mở**). Nếu macOS báo app bị hỏng, mở Terminal và chạy `xattr -cr /Applications/MPets.app` rồi mở lại.
3. MPets không có biểu tượng ở Dock. Biểu tượng của app nằm trên thanh menu ở góc trên bên phải màn hình.

Một số tính năng cần bạn cho phép trong **Cài đặt hệ thống > Quyền riêng tư & Bảo mật**, macOS sẽ tự hỏi khi cần:

- **Ghi âm thanh hệ thống** (macOS 14.2 trở lên): để pet nghe nhạc đang phát và nhảy theo. Máy cũ hơn thì pet chỉ nhảy khi bạn bảo. Nếu Spotify hoặc Nhạc đang phát, macOS hỏi thêm một lần để pet xem tên bài.
- **Trợ năng**: để rạp phim đặt khung phim vào giữa sân khấu và để pet lấy nút trên cửa sổ khác. macOS hỏi lần đầu bạn mở rạp phim. Rạp phim cần Chrome, Edge hoặc Brave. Không có thì phim mở bằng trình duyệt mặc định.
- **Ghi màn hình**: để pet nhặt chữ và hình trên màn hình. Thiếu quyền này pet vẫn đứng được lên cửa sổ của app khác.
- **Micro**: lần đầu chọn vẹt.

App tự cập nhật giống bản Windows, miễn là MPets nằm trong thư mục **Ứng dụng**.

Lần đầu mở, bạn tạo pet của mình: đặt tên, chọn loại, ngoại hình và cách pet xưng hô với bạn. Pet mới nhận nuôi là một em bé. Đổi lại bất cứ lúc nào ở **Cài đặt → Hồ sơ pet**.

Mọi thứ đều nằm trong menu: **chuột phải vào pet**.

## Chọn pet

- **Người**: nam hoặc nữ, nhiều kiểu tóc, màu tóc, trang phục và phụ kiện.
- **Thú cưng**: mèo, chó, thỏ, thằn lằn, gián, rắn, vẹt, vịt. Mèo, chó, thỏ, rắn, vẹt, vịt có nhiều màu.
- **Vẹt nhại tiếng**: vẹt nghe bạn nói qua micro rồi nhại lại bằng giọng the thé của nó, lúc ngay sau khi nghe, lúc bất chợt nói lại câu đã học được. Lần đầu chọn vẹt, app hỏi bạn có cho dùng micro không. Tiếng thu được chỉ nằm trong bộ nhớ khi app đang chạy, không lưu ra file và không gửi đi đâu. Bật tắt trong **Cài đặt > Âm thanh > Vẹt nhại tiếng**. Nếu vẹt không nghe được gì, app mở trang quyền micro của Windows để bạn bật "Cho phép ứng dụng máy tính truy cập micro".
- **Bể cá**: một loại pet riêng, ngang hàng với người và thú cưng (xem bên dưới).
- **Tạo từ ảnh**: dùng ảnh thú cưng hoặc ảnh người thật của bạn. App tự tách nền và cho nhân vật cử động. Có hướng dẫn từng bước và câu lệnh mẫu để nhờ ChatGPT hoặc Gemini vẽ nhân vật theo kiểu **chibi** hoặc **thật** (tỉ lệ như người, vật thật), kể cả ảnh nhiều góc nhìn cho bản 3D. Ảnh 8 góc nhìn được tự nhận ra, kể cả khi bạn nhập ở thẻ 2D. App tự tìm tay, chân và mắt trên ảnh để nhân vật vẫy tay, giơ tay, bước đi và chớp mắt. Câu lệnh mẫu đã kèm quy ước dáng đứng (tay buông hở khỏi thân, hai chân hơi dang, mắt mở) để ảnh tạo ra ghép hoạt ảnh chuẩn.
- **2D hoặc 3D**: bật **Hiển thị 3D** để pet quay đủ mọi hướng. Lăn chuột trên pet để xoay.
- **Tính cách**: lười biếng, năng động, tinh nghịch, nhút nhát, bám người, kiêu kỳ. Tính cách ảnh hưởng tới việc pet thích làm gì và phản ứng ra sao. Pet sinh ra với một tính cách ngẫu nhiên, rồi thay đổi theo cách bạn đối xử với nó (xem **Lớn lên và già đi**).

## Lớn lên và già đi

Pet có vòng đời riêng, chỉ tính lúc app đang mở và pet đang ở trên màn hình:

| Tuổi | Khi nào | Pet thế nào |
|---|---|---|
| Em bé | 4 giờ đầu | Nhỏ, đầu to, chân ngắn. Ngủ nhiều, ham chơi, đi chập chững, nhanh mệt |
| Thiếu niên | Tới 20 giờ | Lớn hơn, vẫn đầu to chân ngắn. Nghịch, hay nhảy trèo |
| Trưởng thành | Tới 150 giờ | Đủ lớn |
| Già | Từ 150 giờ | Màu phai, đầu cúi, người còng, tóc bạc. Đi chậm, nhanh mệt, ngủ và ngồi nhiều |

Pet nhỏ bị đói hay buồn thì lớn chậm lại. Pet già được thương và cho ăn no thì sống lâu hơn, bị bỏ đói thì yếu nhanh hơn. Tới khoảng 200 giờ, pet mất vì tuổi già và để lại ngôi mộ như khi chết đói. Hồi sinh thì pet trở lại tuổi trưởng thành, nuôi pet mới thì bắt đầu lại từ em bé.

Tính cách thay đổi theo cách bạn đối xử: vuốt ve, khen nhiều thì pet bám người. Chơi cùng nhiều thì tinh nghịch, năng động. Cho ăn no, để ngủ nhiều thì lười biếng. Hay trêu chọc, làm giật mình thì nhút nhát. Mắng hoặc bỏ mặc lâu thì kiêu kỳ. Pet càng nhỏ càng dễ đổi tính, già rồi thì khó đổi. Mỗi lần tính cách đổi, app báo vì sao.

## Pet tự sinh hoạt

Khi bạn để yên, pet tự sống cuộc đời của nó:

- Đi dạo, chạy nhảy, leo cạnh cửa sổ, đứng trên khung cửa sổ và đi theo khi cửa sổ di chuyển.
- **Đi lại tự do khắp màn hình** (bật sẵn): pet đi theo mọi hướng, kể cả đường chéo và đường cong. Tắt đi thì pet chỉ đi trên các mép cửa sổ và thanh taskbar như một con vật thật.
- Ngáp, vươn vai, vẫy chào, nhìn theo bạn, mang quà tới tặng (bấm để nhận).
- Ngủ trong ổ hoặc trên giường, có bong bóng giấc mơ: mèo mơ thấy cá, người mơ được giàu có, mơ cãi nhau, mơ tiệc tùng hay mơ đang yêu.
- Đói thì pet ít vận động, đi chậm, chủ yếu ngồi hoặc nằm. Đói hơn nữa thì pet lững thững ra góc gần nhất (góc màn hình nếu đang ở thanh taskbar, góc cửa sổ nếu đang đứng trên cửa sổ), đặt bát trước mặt rồi ngồi đung đưa, giơ chân xin ăn tới khi được cho ăn. Kéo bát đi chỗ khác thì pet đi tới ngậm bát rồi quay lại góc ngồi xin tiếp. Đói thế nào pet cũng không bị bẩn hay rách rưới. Thấy người có mùi là pet người tự đi tắm. Bị bỏ mặc lâu thì buồn và có thể khóc, có lúc ra góc gần nhất ngồi co ro rơi nước mắt. Đang giận thì pet ra góc ngồi dỗi, quay lưng lại, thỉnh thoảng hiện dấu giận. Vuốt ve một lúc là pet hết dỗi. Xoa liên tục khoảng 3 giây thì pet nằm lăn ra cười (thú cưng thì lăn ra gừ gừ thích thú), ngừng tay là pet ngồi dậy. Bạn quay lại là pet mừng rỡ chạy tới. Pet có thêm các dáng ngồi đung đưa, bò sát đất khi đi chậm và lăn lộn trên sàn khi đang vui. Thú cưng thỉnh thoảng đi tiểu tại chỗ (sau khi ăn thì sớm hơn), để lại vũng nước tự khô dần, chổi quét được. Pet người thì vào nhà vệ sinh. Trong nhóm Chơi có thêm ba trò lớn: **Che màn hình** (pet vươn một bàn tay khổng lồ xòe 5 ngón, động vật là bàn chân 4 ngón có đệm hồng, che nửa màn hình, pet vẫn hiện ở góc), **Tặng hoa** (pet người chìa ra một bó hoa to, thú cưng chạy ra xa ngậm một bó hoa rồi chạy lại sát màn hình đưa cho bạn, xong chạy về chỗ cũ) và **Ném phân** (cục phân bay tới, dính bẹt lên màn hình rồi trôi xuống). Bấm vào để cất hoặc lau đi. Khi chính bạn gọi trò che màn hình hay cử chỉ tay, pet giơ một tay lên và cánh tay khổng lồ mọc ra từ đúng bàn tay đó, giữ nguyên tới khi gọi lại lần nữa (phím C bấm lần hai là thu tay về, tối đa 30 giây). Trên màn hình dính được tối đa 5 cục phân cùng lúc. Pet cũng tự làm các trò này: che màn hình khi bị bỏ mặc, tặng hoa khi rất quý bạn, ném phân khi đang bực. Nhấn giữ rồi lắc pet qua lại thì pet chóng mặt, sao bay quanh đầu. Lắc quá lâu là pet nôn. Khi ngủ, bong bóng mơ hiện phía đầu và trong mơ là chính nhân vật của bạn. Pet có **độ thiện cảm** với bạn, hiện bằng vòng **Thân thiết** khi bấm chuột phải vào pet. Cho ăn, vuốt ve, chơi, khen làm thiện cảm tăng. Càng ở bên nhau lâu (chơi minigame, thư giãn, xem phim, chơi bóng, đồ chơi, đèn laser) thì thiện cảm càng tăng dần. Trêu chọc, mắng, lắc, ném mạnh hay bỏ mặc lâu làm thiện cảm giảm. Thiện cảm cao thì pet vui vẻ, hay lại gần, thả tim và nũng nịu. Thiện cảm thấp thì pet buồn bã, ít nghe lời và né tránh bạn.

### Người

| Hoạt động | Diễn ra |
|---|---|
| Làm việc | Ngồi bàn với laptop, gõ phím, suy nghĩ, uống nước, mệt thì ngủ gật. Kiếm xu |
| Ăn | Bàn ăn với đĩa, bát, cốc, đũa. Có món thích, có món không thích |
| Tắm | Bồn tắm đầy bọt, kéo rèm, kỳ cọ, gội đầu, xong bước ra sạch bóng |
| Đi ngủ | Leo lên giường, kéo chăn, đèn tắt và màn hình tối dần quanh giường |
| Tập thể dục | Yoga, chạy, nhảy dây, nâng tạ, squat, giãn cơ, aerobic, đạp xe |
| Làm đẹp | Bàn trang điểm, chải tóc, thoa son, chụp selfie, tạo dáng. Nam thì chỉnh trang nhanh |
| Chơi game | Ngồi ghế lười chơi điện tử, thắng thì mừng, thua thì cáu |

### Thú cưng

| Hoạt động | Diễn ra |
|---|---|
| Ăn | Bát rơi xuống chỗ con trỏ, pet tới ăn rồi liếm mép |
| Tắm | Kéo pet vào chậu nước rồi rê chuột để kỳ cọ. Pet có thể té nước hoặc nhảy trốn |
| Đi vệ sinh | Để lại "quà", để lâu sẽ bốc mùi. Kéo vào thùng rác để dọn |
| Chơi | Mỗi loài có đồ chơi riêng: mèo vờn cuộn len, chó ngoạm bóng mang về chỗ con trỏ, thỏ có cà rốt... |

**Đồ của pet**: mỗi thú cưng có một chỗ ở và một khu vui chơi riêng nằm trên màn hình (mèo có ổ mèo và trụ leo, chó có nhà chó và bục nhảy, thỏ có chuồng thỏ và lâu đài gỗ...). Pet về ổ của mình để ngủ, và thỉnh thoảng tự trèo lên khu vui chơi, nhảy từng bục lên đỉnh, nằm nghỉ trên đó rồi nhảy xuống. Bấm vào ổ để cho pet đi ngủ, bấm vào khu vui chơi để pet ra chơi. Kéo để đặt chúng ở chỗ khác. Bật tắt trong **Cài đặt > Đồ của pet**.

**Nhảy theo nhạc**: khi máy tính phát nhạc (Spotify, YouTube, trình phát bất kỳ), pet nghe ra loại nhạc và nhảy theo đúng nhịp. Nhạc buồn, nhạc nhẹ thì pet ngồi lắc lư, ngân nga, có khi rơi nước mắt. Nhạc vừa phải thì gật gù, đung đưa. Nhạc sôi động thì nhảy, nhún, xoay người, bật nhảy. Nhạc house thì nhún theo phách, lắc vai, bước trượt ngang, và khi nhạc sôi động hoặc nhạc house, một **quả cầu disco** thả xuống từ mép trên màn hình, tắt nhạc là quả cầu tự kéo lên, xoay lấp lánh, chiếu tia đèn nhiều màu như trong bar. Bấm vào quả cầu để bật tắt đèn chiếu. Nhảy làm pet vui lên, hết chán, nhưng đói nhanh hơn và mau mệt. Mệt thì pet chỉ ngồi lắc lư, kiệt sức thì nghỉ hẳn. Hết nhạc pet cúi chào. Bạn cũng có thể bảo pet nhảy trong nhóm **Vui chơi** hoặc gõ "nhảy đi" khi trò chuyện. Pet chỉ nghe nhạc máy đang phát, không tính tiếng của chính MPets và không dùng micro. Bật tắt trong **Cài đặt > Âm thanh**: Nhảy theo nhạc, Quả cầu disco, Đèn chiếu của quả cầu.

**Ngày và đêm**: theo giờ trên máy, mặc định từ 22 giờ tới 7 giờ là ban đêm. Khi đêm xuống, pet, bể cá, chuồng gà vịt và chuồng gia súc tự tắt đèn đi ngủ. Muốn gọi dậy hẳn thì bật đèn: bấm đèn ngủ cạnh giường hoặc nút **Bật đèn** trong bong bóng của pet, bể cá hay chuồng. Chạm vào con đang ngủ thì nó chỉ dậy một lúc, ngái ngủ, dụi mắt, ngáp, rồi ngủ tiếp. Sáng ra tất cả tự dậy. Đổi giờ trong **Cài đặt**, mục **Giờ ngủ**, chọn "Chỉ ngủ khi mệt" để tắt.

Việc do bạn giao (bấm trong menu) thì pet làm tới nơi tới chốn: đi ngủ thì ngủ tới khi đầy vạch năng lượng, làm việc, chơi game, tập thể dục, làm đẹp thì làm tới khi đói hoặc kiệt sức, ngồi, nằm, nằm dài, năn nỉ, quay lưng, ngồi góc thì giữ nguyên tới khi đói. Bấm vào pet không làm pet bỏ dở. Chỉ khi bạn kéo pet ra chỗ khác (hoặc bấm lại đúng việc đó trong menu) pet mới dừng.

## Chơi với pet

| Bạn làm | Pet phản ứng |
|---|---|
| Rê chuột lên pet, bấm vào pet | Vui vẻ, thả tim |
| Vuốt đầu, cằm, lưng | Nhắm mắt thích thú, gừ gừ |
| Vuốt bụng | Thân rồi thì nằm ngửa, chưa thân thì cáu |
| Chạm đuôi, bấm liên tục | Giật mình, khó chịu, bỏ đi |
| Kéo thả pet | Pet ở lại đúng chỗ bạn thả |
| Ném mạnh | Pet bay theo đà rồi rơi xuống |

**Đồ chơi và đồ vật**: bóng, cuộn len, chuột đồ chơi, bát ăn, bàn làm việc, giường... đều cầm lên được. Giữ chuột trái để kéo đồ chơi lại gần, pet sẽ chạy tới chơi. Thả ở đâu thì đồ nằm yên ở đó, kể cả giữa màn hình. Muốn bóng bay và nảy thì vung chuột rồi thả. Muốn cất đi thì ném vào thùng rác. Pet không tự lấy đồ chơi ra, và đồ bạn lấy ra sẽ nằm đó cho tới khi bạn cất.

**Bút laze**: cầm bút chiếu chấm đỏ, mèo sẽ đuổi theo bắt. Bút dựng đứng khi cầm và nằm xuống khi thả.

**Minigame** (pet người): đánh cầu với pet bằng con trỏ, xếp hình, bắn máy bay. Bấm phím để giành quyền điều khiển, bỏ tay ra thì pet chơi tiếp.

## Bể cá

Chọn **Nhân vật > Bể cá** (hoặc **Loại pet: Bể cá** trong Hồ sơ pet) để nuôi một bể cá thay cho người hay thú cưng. Muốn giữ pet đang nuôi và có thêm bể thì bật **Bạn đồng hành > Bể cá**. Kéo bể bằng chuột để đặt ở bất kỳ đâu trên màn hình.

Bể có sẵn 3 con cá nhỏ, nuôi được tối đa 10 con. Bấm chuột phải vào bể để mở các thanh nút nằm dọc cạnh trên và cạnh dưới của bể, kèm thông tin của bể. Bấm chuột phải vào một con cá để xem riêng con đó.

- **Mua cá** bằng xu: 27 loài từ nhỏ như cá bảy màu, neon, tép tới to như koi, cá mập cảnh, cá heo, cá sấu, cá rồng, giá 5 tới 120 xu. Có cả lươn, rùa, cua, sứa, bạch tuộc, cá đuối, kỳ giông Mexico. Cá lớn dần, nuôi tốt thì sinh cá con, bán lại được. Cá cũng già đi: cá nhỏ già sau khoảng 48 giờ, màu phai, bơi chậm, không đẻ nữa, rồi chết già ở khoảng 64 giờ. Cá càng to sống càng lâu, cá rất to sống gấp đôi.
- **Cho ăn, thay nước, cọ rêu**: thức ăn thừa và cá to làm nước nhanh bẩn. Cá bị bỏ đói lâu sẽ yếu dần rồi chết.
- **Kéo cá ra ngoài**: giữ chuột trái kéo một con cá ra khỏi bể rồi thả ở bất kỳ đâu trên màn hình. Cá ở lại đúng chỗ đó, bơi trong một bong bóng nước nên không chết. Rùa, cua, cá sấu thì đi dạo ngay tại chỗ bạn thả. Khi cho ăn, cá ở ngoài cũng có phần. Kéo thả vào bể để đưa cá về. Muốn chuyển cả bể thì kéo ở chỗ không có cá.
- **Nước quá bẩn thì cá nhảy ra ngoài**. Kéo cá về bể hoặc đặt sang chỗ khác trong 5 phút, để lâu hơn là cá chết. Cầm **vợt** để tự vớt cá ra.
- **Rùa, cua, cá sấu** lên cạn thoải mái, không chết khi ra ngoài. **Cá sấu** bị bỏ đói quá lâu sẽ đớp cá nhỏ trong bể.
- **Tiểu cảnh**: rừng thủy sinh, núi đá, thành cổ, tàu đắm, vườn Nhật, rạn san hô. Có thêm đồ trang trí (rong, san hô, lâu đài, rương báu, thợ lặn) và thiết bị (máy lọc, sục khí, ốc dọn rêu, trai cho ngọc, mỗi viên bán được 20 xu).
- Chọn 3 cỡ bể, bật tắt đèn. Gõ vào kính thì cá giật mình, cá nóc phồng lên.

## Chuồng gà vịt và chuồng gia súc

Bấm chuột phải vào pet, mở nhóm bạn đồng hành rồi chọn **Chuồng gà vịt** hoặc **Chuồng gia súc**. Hai chuồng độc lập, kéo đi đâu cũng được.

| Chuồng | Con vật | Cho gì |
|---|---|---|
| Gà vịt | Gà mái, gà trống, vịt, ngỗng, chim cút | Trứng |
| Gia súc | Lợn, bò, dê, cừu, ngựa, kỳ lân | Nấm cục, sữa, len (ngựa và kỳ lân nuôi để cưỡi) |

- **Công tắc đèn** trong bong bóng của chuồng: tắt đèn thì cả đàn vào chuồng ngủ, bật đèn thì dậy, ban ngày hay ban đêm đều được. Đèn tự tắt khi đêm xuống và tự bật khi trời sáng.
- Cho ăn, dọn phân, nhặt trứng, sữa, len hay nấm để đổi xu. Bấm chuột phải vào từng con để xem tình trạng hoặc bán.
- Chuồng gia súc có máng: bấm cho ăn thì cỏ được đổ vào máng, con nào đói tự tới máng ăn.
- Chuồng gia súc chứa tối đa 8 con. Nuôi hai con trưởng thành cùng loại và cho ăn no thì chúng sinh con.
- **Kỳ lân** không bán. Khi mua ngựa có 8% gặp kỳ lân, ngựa con mới sinh có 12%, nếu bố hoặc mẹ là kỳ lân thì 35%.
- **Cưỡi và dắt đi dạo**: kéo pet thả lên lưng gia súc đã lớn để cưỡi đi khắp màn hình, nhấc pet ra để xuống. Kéo gia súc thả vào pet thì pet dắt nó đi dạo.
- **Bắt gà vịt**: pet đuổi theo một con tới khi nó mệt, bắt lấy rồi bế (thú cưng thì ngậm) đi một vòng mới thả. Kéo pet thả lên con vật, hoặc kéo con vật thả vào pet, thì pet bế ngay. Gia súc còn bé cũng bế được.
- **Pet chơi với vật nuôi**: bấm chuột phải vào một con, bong bóng hiện ngay trên đầu nó để bảo pet cưỡi, dắt đi dạo, bắt, vuốt ve (thú cưng thì làm quen) hoặc rượt chơi. Pet người còn chăm giúp cả chuồng: cho ăn, nhặt đồ, dọn dẹp. Lúc rảnh pet cũng tự ra chơi với chúng. Con vật đang ở ngoài chuồng cũng chơi được như vậy.

## Chết đói và ngôi mộ

Pet đói 100% thêm khoảng 3 giờ khi bạn đang dùng máy mà không cho ăn thì sẽ chết. App báo trước hai lần. Lúc bạn rời máy hoặc tắt app thì không tính. Pet cũng có thể mất vì tuổi già. Có thể tắt cả hai ở **Cài đặt > Thói quen > Có thể chết**, khi đó pet già sống mãi.

Pet chết thì để lại một ngôi mộ ở cạnh dưới màn hình, kéo sang trái phải được. Bấm chuột phải vào mộ để mở bong bóng:

- **Thắp hương** (linh hồn pet hiện về), **đặt hoa**, **cúng cơm**. Mầm cỏ nhú lên ngay trong giờ đầu, có hương hoa thì cỏ mọc um tùm chậm hơn.
- **Dọn sạch mộ**, hoặc cầm **liềm** rồi kéo qua cỏ để cắt.
- **Hồi sinh** bằng 50 xu, hoặc **nuôi pet mới** và giữ lại ngôi mộ.

Không dọn thì sau khoảng 3 ngày cỏ, rêu, dây leo phủ kín và leo lên màn hình. Thêm khoảng 1 ngày nữa sẽ xảy ra một trong hai chuyện: pet đào mộ chui lên thành **bộ xương**, hoặc chỗ đó thành khu rừng nhỏ có chim, bướm, thỏ, sóc, ếch, ban đêm có đom đóm và nhím.

## Hai pet chơi với nhau

Vào Cài đặt → **Bạn đồng hành** để có thêm một người bạn:

- **Hai con vật**: chào nhau, rượt đuổi, cùng chơi đồ chơi, chơi laze (một con cầm bút chiếu, con kia đi bắt), và thỉnh thoảng đánh nhau. Đặt hai con sát nhau là chúng gầm gừ rồi lao vào đánh nhau, con thua bỏ chạy. Pet trong phòng của máy khác cũng vậy.
- **Nam và nữ**: đặt cạnh nhau thì pet nam thơm pet nữ, pet nữ ngượng ngùng. Áp dụng cho cả bạn đồng hành và pet trong phòng.
- **Hai người bạn gái**: cùng đi mua sắm rồi xách túi về, cùng làm đẹp, chụp hình, và đôi khi cãi nhau rồi giận dỗi bỏ đi.
- **Bạn khác giới**: thành người yêu của pet. Hai người đi dạo cạnh nhau, ôm nhau, có cãi nhau thì cũng làm lành ngay.
- **Người và con vật**: thỉnh thoảng người dắt con vật đi dạo bằng dây.
- Người bạn có thể là nhân vật có sẵn (nam hoặc nữ) hoặc **tạo từ ảnh** của bạn.

## Tâm trạng và biểu cảm

- Bấm chuột phải vào pet: bốn vòng chỉ số quanh pet là **No**, **Sạch**, **Vui** và **Thân thiết**. Mỗi vòng có icon riêng chạy theo chỉ số.
- **Vui** và **Thân thiết** cần bạn quan tâm. Không chơi, vuốt ve hay cho ăn khoảng 2 phút là Vui bắt đầu tụt, bỏ mặc nửa tiếng thì còn khoảng 25 dù pet vẫn no và sạch. Thân thiết giảm sau 5 phút, bỏ mặc lâu thì mất khoảng 45 điểm mỗi giờ. Tắt app thì mỗi giờ pet buồn đi một chút và bớt thân vài điểm. Vuốt ve, chơi, cho ăn là các chỉ số lên lại.
- Thỉnh thoảng pet tự hiện biểu cảm trên đầu theo tâm trạng: vui, cười lớn, yêu, ngầu, buồn, khóc, giận, buồn ngủ, đói, mệt.
- Bạn chọn biểu cảm cho pet bằng bong bóng mặt cười khi bấm chuột phải vào pet, hoặc ở menu khay → **Biểu cảm**.

## Chơi qua mạng LAN

Pet trên các máy cùng mạng nội bộ (wifi nhà, văn phòng) chơi với nhau, tối đa 10 pet một phòng. Mở menu khay → **Chơi qua mạng LAN**:

- Bấm chuột phải vào pet: dưới các bong bóng có thanh phòng. Bấm nút **+** để tạo phòng, app cho bạn mã PIN 6 số. Máy khác gõ mã PIN vào ô rồi bấm nút mũi tên (hoặc Enter) là vào phòng, app tự tìm phòng trong mạng. Không tìm thấy thì gõ IP + PIN, vd `192.168.1.5 123456`.
- Khi đã vào phòng, nút vào phòng và nút **+** đổi thành nút tay cầm và nút rời phòng. Ô nhập hiện mã PIN của phòng và số pet, bấm vào ô để mở menu phòng.
- **Tự điều khiển pet**: bấm nút tay cầm (chỉ có khi đã vào phòng). Pet đứng yên và một tay cầm bật ra từ chỗ pet rồi rơi xuống cạnh pet. Phím chữ thập đưa pet đi lên, xuống, trái, phải khắp màn hình. Nút xanh lá là nhảy (bấm thêm lần nữa khi đang trên không để nhào lộn), nút xanh dương là ngồi rồi nằm, nút cam nhỏ là lăn lộn, nút hồng mở menu hành động. Khi không bật đi tự do, mũi tên xuống cho pet nằm rạp và bò, mũi tên lên để đứng dậy. Có thể bấm thẳng nút trên tay cầm, hoặc bấm vào tay cầm (đèn nhỏ sáng xanh) rồi dùng phím mũi tên trên bàn phím, phím tắt: Space nhảy (bấm lần nữa khi đang trên không để nhào lộn), X nhào lộn, S ngồi rồi nằm, B bò, R lăn, C che màn hình, F tặng hoa, P ném phân, G nhặt hoặc thả chữ, biểu tượng, nút bấm gần pet (pet ngậm theo khi đi), T ném đồ đang cầm (chỗ cũ để trống tới khi bạn kéo món đó về đúng chỗ, hoặc cửa sổ bên dưới di chuyển, đổi hay ẩn đi, pet đi ngang qua không làm nó hiện lại), K đá, J đấm, Enter mở menu, H xem danh sách phím, Esc thôi dùng bàn phím. Các phím này cũng dùng được trên tay cầm điều khiển pet máy khác trong phòng. Khi bạn điều khiển pet máy khác, câu thoại của pet hiện trên máy bạn chứ không hiện bên máy kia (máy kia chỉ hiện tin chat bạn gửi). Pet nhặt được gì thì bạn thấy pet cầm đúng món đó trên màn hình của mình. Đấm, đá trúng đồ đang cầm hoặc chữ, nút gần đó thì chúng văng đi. Trúng khung cửa sổ hay cạnh màn hình thì kính nứt (tự mờ dần sau khoảng 20 giây), đá còn làm màn hình nháy sọc một lúc. Trúng pet khác thì pet đó bị hất văng, lăn mấy vòng và giảm thiện cảm. Nếu đó là pet của người khác đang sang chơi, máy chủ của pet đó cũng nhận tin và pet bên đó giận dỗi. Đấm và đá cũng có trong nhóm trò lớn của menu. Tay cầm kéo đi đâu cũng được, thả ở đâu nằm yên ở đó. Kéo vào thùng rác hoặc bấm lại nút tay cầm thì pet tự di chuyển như cũ.
- **Tương tác với pet máy khác**: bong bóng hai người bạn trong popup chính, có khi phòng có từ 2 pet. Phòng nhiều người thì app hỏi bạn chọn ai, bấm dòng "Với: ..." dưới bong bóng để đổi người. Các bong bóng: vuốt ve, thả tim, cho ăn, tắm, đi ngủ, ném bóng, tay cầm dắt pet đó đi (lên xuống trái phải), năm trò phá hoại (nghịch chuột, phá màn hình, đuổi chuột, che màn hình, ném phân), tặng hoa, sang chơi và nhắn riêng. Menu từng người trong phòng có thêm mục **Cử chỉ tay** (chào, nắm đấm, chỉ tay, suỵt, giơ chân) để pet máy đó giơ tay lớn lên màn hình chủ của nó.
- **Nhắn tin**: bấm bong bóng trò chuyện của pet rồi gõ, tin nhắn hiện trên pet của cả phòng. Muốn nhắn riêng thì chọn tên pet trong menu phòng → **Nhắn tin**.
- **Ghép hình**: bấm chuột phải vào pet, chọn **Vui chơi** rồi bong bóng mảnh ghép (cần vào phòng). Chọn 12, 24, 48 hoặc 96 mảnh rồi chọn ảnh, cả phòng cùng ghép vào khung trống. Các mảnh rơi xuống thành đống ở góc dưới màn hình, nhặt lên đặt ở đâu cũng được. Giữ chuột phải trên một mảnh rồi quét qua các mảnh khác để gom cả loạt, thả ra thì chúng xếp gọn thành một cụm ở đó. Kéo mép hoặc góc cửa sổ để phóng to, thu nhỏ. Bấm Esc để tạm cất, mở lại cũng ở bong bóng đó.
- **Vẽ lên màn hình**: bấm chuột phải vào pet, chọn **Vui chơi** rồi bong bóng bút chì (cần vào phòng). Nét vẽ hiện ngay trên màn hình của cả phòng. Người đang xem bấm bong bóng đó để vẽ cùng, bấm lần nữa hoặc bấm **Đóng** để cất bút.
- **Biểu cảm**: bong bóng mặt cười khi bấm chuột phải vào pet. Biểu cảm hiện trên pet của bạn và của cả phòng.
- Với từng pet trong phòng: **Gửi biểu cảm**, **Vuốt ve**, **Thả tim**, **Tặng hoa**, **Di chuyển pet này** (một tay cầm bật ra từ pet của bạn để dắt pet của máy kia đi), **Phá hoại**, **Điều khiển** (cho ăn, tắm, đi ngủ, ném bóng, ngồi, nằm, khen), **Oẳn tù tì**, và **Sang chơi với pet này**: pet của bạn sang màn hình máy kia chơi cùng pet ở đó khoảng 2 phút, có hiện tên, rồi tự về. Chủ phòng còn **Mời ra khỏi phòng** được.
- **Phá hoại**: trong nhóm tương tác, chọn **Nghịch chuột** (pet máy kia giành con trỏ chuột của chủ nó), **Phá màn hình** hoặc **Đuổi chuột**. Pet bên kia nói ai đã xúi nó.
- **Rạp phim**: dán link YouTube, TikTok... vào ô trò chuyện rồi gửi. Một rạp phim có rèm và sân khấu hiện giữa màn hình và phát video ngay trong rạp. Các máy khác nhận thông báo ai đang muốn mở hoặc đổi video: bấm ✓ để mở rạp, × để bỏ qua. Mỗi máy tự phóng to, thu nhỏ, ẩn hoặc tắt rạp của mình.
- Bấm nút thu nhỏ thì rạp thành một chiếc máy hát: đĩa than quay, nốt nhạc bay ra từ loa, loa phập phồng theo nhạc. Giữ chuột rồi kéo để đổi chỗ như các vật khác. Bấm một lần để hiện nút mở lại rạp và nút tắt. Kéo vào thùng rác cũng là tắt.
- **Âm thanh qua mạng**: khi bạn vuốt ve, cho ăn, tắm hay xúi phá pet máy khác, máy bạn nghe luôn tiếng pet đó phản ứng trong vài giây. Pet sang chơi mang theo giọng mà chủ nó đã tự ghi âm (nén nhỏ, gửi một lần), nên trên máy bạn nó kêu đúng giọng của nó. Máy nào tắt âm thanh thì máy đó không nghe.
- Mỗi pet thấy tình trạng của các pet khác (no, sạch, vui, thân, đang làm gì) ngay trong menu.

**Bảo mật**:

- Chỉ máy tạo phòng mở cổng, và chỉ nhận máy trong mạng nội bộ.
- Mã PIN không bao giờ được gửi đi: máy vào phòng chỉ chứng minh mình biết PIN. Nhập sai 5 lần thì địa chỉ đó bị khóa 1 phút. Chủ phòng có thể mời một pet ra khỏi phòng.
- Lệnh từ máy khác chỉ làm được những việc trong danh sách trên, không đụng tới cài đặt hay tệp của bạn.
- Dữ liệu trong phòng không được mã hóa, nên đừng nhắn thông tin nhạy cảm. Chỉ dùng ở mạng bạn tin tưởng.

## Trò chuyện

Pet nói bằng bong bóng thoại trên đầu, bạn trả lời bằng bong bóng của mình. Chỉ pet người biết nói, thú cưng thì kêu theo tâm trạng.

- Pet tự bắt chuyện: chào theo giờ, hỏi thăm, kể chuyện, kể chuyện cười, rủ chơi, nhắc bạn nghỉ mắt, uống nước, đi ngủ khi khuya.
- Bạn có thể tâm sự, khen, hỏi giờ, hỏi tên, hoặc sai pet làm việc: "đi ngủ đi", "đi tắm", "ăn đi", "tập yoga", "chơi game", "thay đồ"...
- Pet nhận ra khi bạn vui hay buồn ("huhu", ":(", "haha"...) và hỏi han lại.
- Gặp câu cần tra cứu (thời tiết, giá vàng, "... là gì"...), pet mở trình duyệt tìm giúp bạn.

## Pet nghịch ngợm

Bật **Nghịch cửa sổ app** (Cài đặt → Di chuyển và nghịch ngợm) để pet nghịch màn hình. Tất cả chỉ là hình vẽ đè lên trên: app thật của bạn không bị ảnh hưởng, và mọi thứ tự trở lại bình thường.

- Đẩy, tha, hất tung chữ và biểu tượng, cào xước, nằm đè lên.
- Gặm một góc cửa sổ, gặm hoặc ném nút bấm và ô nhập liệu, gặm mất một đoạn chữ, xáo trộn chữ.
- Đào hố trên màn hình, đi ra chỗ khác để lại vết chân bùn. Đi ngang qua hố là lại dính bùn. Vết chân mờ dần sau khoảng 30 giây. Khi có bẩn, cây chổi hiện ở góc dưới bên phải, bạn cầm lên quét là sạch.

Bật **Nghịch con trỏ chuột** để pet điều khiển luôn con trỏ thật: ngoạm và tha đi chỗ khác (lâu nhất 30 giây), gạt văng hay ném con trỏ bay đi. Kéo chuột hoặc bấm chuột là bạn giành lại ngay, và pet sẽ đuổi theo trong 10 giây để giành lại.

## Cửa hàng và giọng nói

- Hồ sơ pet, Cửa hàng, Âm thanh và Ủng hộ ghép thành một bộ tab ở đầu cửa sổ: bấm tab để chuyển qua lại, cửa sổ mới mở đúng chỗ cửa sổ cũ, chỉnh sửa trong hồ sơ được giữ lại. Tab Âm thanh có nút bật tắt âm, bốn mức âm lượng và phần ghi giọng cho pet. Tab Ủng hộ là trang giới thiệu có mã QR. Các cửa sổ tab dùng chung một cỡ phóng to nên chữ và tab trông như nhau ở mọi tab.
- Cửa hàng, cài đặt, nhập nhân vật, kết nối LAN, giọng của pet và giới thiệu mở thành cửa sổ có nút trên thanh taskbar và luôn nổi trên các cửa sổ khác.
- **Cửa hàng trang phục, phụ kiện**: mua mũ, kính, nơ, quần áo cho pet bằng xu kiếm được khi pet làm việc, chơi game hoặc nhận quà mỗi ngày. Cửa hàng có cùng cỡ với các cửa sổ khác, lăn chuột hoặc bấm thanh cuộn để xem thêm món.
  - Người: thêm đồ ngủ, sơ mi caro, áo phao, váy công chúa, mũ phù thủy, tai mèo, mũ cao bồi, ba lô, đồng hồ.
  - Thú cưng: thêm mũ phù thủy, vòng hoa, mũ cao bồi, kính tròn, kính tim, khăn len, vòng ngọc trai.
  - **Nhân vật tạo từ ảnh** cũng mặc được phụ kiện: mũ, kính, đồ đeo cổ được vẽ thẳng lên ảnh. App tự tìm đỉnh đầu (với thú thì đặt mũ giữa hai tai), mắt và cổ. Ảnh xoay nhiều hướng thì mũ và đồ đeo cổ có ở mọi hướng, kính chỉ hiện ở hướng thấy mặt.
- **Giọng của pet**: ghi âm giọng của bạn hoặc tải file âm thanh cho từng hành động (vui, buồn, ăn, ngủ, chào...). Có hình minh hoạ cho mỗi hành động.
- **Âm thanh** (tắt sẵn): bật ở Cài đặt → Âm thanh. Tiếng kêu là âm thanh thật, liền mạch khi vuốt ve hay lúc ngủ. Có cả tiếng đào bới, cào màn hình, quét chổi, gõ phím khi làm việc, chụp ảnh selfie, dây nhảy vút qua, chuột đồ chơi kêu chít chít, tiếng nảy khi pet nhảy cẫng lên và thỉnh thoảng... xì hơi.
- **Giọng người đa cảm xúc**, riêng cho nam và nữ: cười khúc khích, ngân nga, hát, nói bâng quơ, thở dài, khóc nức nở, cãi nhau, ợ sau khi ăn, uống nước, vỗ tay khi thắng, thở dốc khi tập, kêu đau khi ngã, tiếng nước khi tắm. Mọi tiếng đều chỉnh được trong cửa sổ giọng nói tùy chỉnh.

## Cài đặt khác

Cỡ pet, mức tự sinh hoạt, mức nói chuyện, giờ đi ngủ và giờ thức dậy, làm tối màn hình khi pet ngủ, đuổi theo chuột, khởi động cùng Windows. Pet tự ẩn khi bạn mở ứng dụng toàn màn hình.

## Cập nhật

App tự kiểm tra bản mới mỗi lần mở và mỗi ngày một lần khi đang chạy (tắt **Tự động cập nhật** ở Cài đặt → Ứng dụng → Cập nhật). Có bản mới thì app tự tải, kiểm tra rồi khởi động lại. Nếu bạn đang ở trong phòng hoặc đang chơi, app đợi tới khi xong mới cập nhật. Muốn cập nhật ngay thì bấm **Kiểm tra cập nhật** một lần là đủ. App không gửi đi bất kỳ thông tin nào của bạn, ngoài phòng LAN do bạn tự mở hoặc tự vào.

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

Tạo bởi [OPSASS](https://github.com/OPSASS).

## Buy me a coffee

Nếu bạn thấy MPets dễ thương, mời mình một ly cà phê nhé ☕

<img src="assets/buy-me-a-coffee.jpg" alt="Buy me a coffee - VietQR" width="280">
