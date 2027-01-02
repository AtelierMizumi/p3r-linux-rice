# Hướng dẫn sử dụng

[English](GUIDE.md) · [README](../README.vi.md) · [Danh sách phím đầy đủ](keybindings.md)

`Super` là phím có biểu tượng Windows. Quên phím nào cứ bấm **`Super+/`**: trang SHORTCUTS hiện ra ngay trên màn hình. `Tab` chuyển giữa ba trang (Menu, Windows, Desktop), và bàn phím dưới danh sách sáng lên đúng các phím của dòng đang chọn. Muốn đổi thì chọn dòng đó, bấm `Enter` (hoặc bấm chuột), rồi bấm tổ hợp mới; `Del` trả về phím cũ. Nếu tổ hợp đang thuộc dòng khác thì hai dòng đổi phím cho nhau.

## 1. Đăng nhập

Màn đăng nhập là trang Load của game, mỗi phiên làm việc là một ô lưu.

| Phím | Việc |
|---|---|
| Gõ chữ | Vào thẳng ô mật khẩu |
| `↑` `↓` | Chọn phiên, chọn **P3R Desktop (Niri)** |
| `Enter` | Đăng nhập |
| `F10` | Ngủ, khởi động lại, tắt máy |
| `F2` | Đổi người dùng, khi máy có nhiều người |

## 2. Năm phím cần nhớ

| Phím | Việc |
|---|---|
| `Super+Space` | Mở menu |
| `Super+D` | Tìm và mở ứng dụng: gõ tên rồi `Enter` |
| `Super+Enter` | Mở terminal |
| `Super+Q` | Đóng cửa sổ |
| `Super+Escape` | Khóa màn hình |

## 3. Menu

Trong menu: phím mũi tên để đi, `Enter` để chọn, `Tab` để sang trang bên, `Escape` để lùi. Gõ chữ ở menu gốc là tìm kiếm ngay.

| Mục | Dùng để | Mở thẳng |
|---|---|---|
| **Skill** | Mở ứng dụng, tìm cửa sổ | `Super+D` |
| **Item** | Lịch sử clipboard, file gần đây | `Super+Shift+V` |
| **Equip** | Âm lượng, loa/tai nghe, micro, màn hình, Bluetooth | `Super+S` |
| **Persona** | Các cửa sổ và workspace đang mở | `Enter` để tới đó, `Space` để xem kỹ một cửa sổ |
| **Stats** | CPU, RAM, nhiệt độ, đồ họa, ổ đĩa, mạng, pin, swap; chế độ nguồn ở dòng cuối | `Enter` mở thẻ chi tiết của dòng đang chọn, mũi tên sang thẻ kế, `Esc` về danh sách |
| **Quest** | Việc cần làm, dịch vụ, gói cập nhật | `Enter` đánh dấu xong, `Del` hai lần để xoá, `I` để xem kỹ |
| **Social Link** | Wi-Fi, WARP, VPN và Bluetooth (`Super+W`): thanh trên cùng cho biết đang nối, đã nối hay nối lỗi | `Enter` để nối; trên mạng đang dùng, `Enter` hai lần để ngắt. `Del` hai lần để quên mạng đã lưu, `R` để quét, `Space` để xem kỹ. Mạng mới sẽ hỏi mật khẩu (`Tab` để hiện) |
| **Calendar** | Lịch, việc trong ngày, pha trăng | |
| **System** | Khóa, ngủ, đăng xuất, khởi động lại, tắt máy | |
| **Config** | Những thứ đặt một lần rồi giữ: chuyển động, tiếng, ánh sáng ấm, touchpad, chuột, bàn phím, lúc rời máy | `Super+Alt+S` |

**Config** mở ra với sáu nhóm và giá trị đang đặt của từng nhóm; `Enter` để vào một nhóm. Trong nhóm, `←` `→` đổi giá trị và có tác dụng ngay, `Del` đưa về mặc định, `Tab` sang nhóm kế. `Enter` bật tắt, hoặc mở danh sách giá trị. `Esc` về danh mục bên trái.
Trang Sound cho thấy tiếng đang phát, ảnh lớp học cho thấy ánh sáng ấm (nửa trái là lúc tắt, nửa phải là lúc bật, kể cả khi bạn đang tắt nó), còn Keyboard có ô để thử giữ phím và hình bố cục bàn phím.
"Set in niri.kdl" nghĩa là file riêng của bạn đang quyết định mục đó.
Thứ hay chỉnh thì ở trang khác: âm lượng và độ sáng ở **Equip**, Wi-Fi ở **Social Link**, chế độ nguồn ở **Stats**.
**Social Link › Wi-Fi › More** mở cửa sổ cho mạng ẩn, mạng trường/công ty cần tài khoản, DNS và VPN.
**Config › Power** đặt sau bao lâu không đụng máy thì tắt màn hình, khóa máy. Cả hai mặc định là không.

Ở **Equip**: `←` `→` chỉnh âm lượng, `Space` tắt tiếng, `Enter` chọn loa hoặc micro. Phím nhạc dừng, chuyển bài của thứ đang
phát. Cắm USB hay thẻ nhớ thì có tin nhắn: bấm vào để mở, bấm tin tiếp theo trước khi rút ra (`Super+N` để tìm lại). Pin còn 20, 10 và 5 % thì có tin nhắc cắm sạc.

Ở **Persona**: mỗi chương trình có một Persona đại diện, hiện theo cửa sổ đang chọn, hoặc theo cửa sổ đứng trước của workspace
đang chọn. Một chương trình luôn gặp đúng một Persona; chỉ có 12 con nên hai chương trình có thể trùng nhau.

`Space` ở **Persona** mở trang riêng của một cửa sổ: bộ nhớ, CPU, swap, số file đang mở và tuổi của chương trình, cùng tám việc làm
được với nó. `↑` `↓` chọn, `Enter` làm: tới đó, đưa về đây, toàn màn hình, thả nổi hoặc xếp lại, đưa ra giữa, chụp ảnh, cho một
workspace riêng, đóng (có hỏi lại). `Space` ở **Social Link** mở trang riêng của một kết nối: lá bài, sóng hoặc pin thành rank 1
đến 10, và những gì biết về nó. Ở cả hai trang, `←` `→` sang cái kế tiếp, `Esc` về danh sách.

`i` ở **Equip** mở trang riêng của một thiết bị: loại, cách kết nối, âm lượng, định dạng và trạng thái; màn hình thì có độ phân giải và
độ sáng, thiết bị Bluetooth thì có pin. `↑` `↓` sang thiết bị khác; `←` `→`, `Space` và `Enter` làm đúng việc như ở danh sách.
`Space` ở **Item** cho xem bên trong một mục clipboard hoặc một file: ảnh (PNG và JPEG), những dòng đầu của văn bản, màu. Sau đó
`Enter` để chép lại, mở link, lưu ảnh vào thư mục Pictures, mở file, hiện trong thư mục, chép file hoặc đường dẫn; `←` `→` sang mục
kế tiếp.

`i` ở **Quest** mở trang riêng của một việc hoặc một dịch vụ. Việc thì đánh dấu xong, mở lại hoặc xoá. Dịch vụ thì cho biết chạy bao
lâu, dùng bao nhiêu, và vì sao dừng nếu bị lỗi; `↑` `↓` rồi `Enter` để bật, dừng hoặc khởi động lại, dừng thì có hỏi lại. Những dịch vụ giữ cho phiên
chạy, như niri, không dừng được ở đây. Tab **Packages** liệt kê những gói mà lần nâng cấp toàn bộ gần nhất đã đổi (Arch).

## 4. Cửa sổ và workspace

Cửa sổ xếp thành cột trên một dải ngang dài; workspace là các tầng, hiện ở góc trái (`1F`, `2F`…).

| Phím | Việc |
|---|---|
| `Super+←` `→` | Sang cửa sổ bên cạnh |
| `Super+Shift+←` `→` | Dời cửa sổ |
| `Super+1` … `9` | Tới tầng 1 … 9 |
| `Super+Shift+1` … `9` | Đưa cửa sổ sang tầng đó |
| `Super+R`, `Super+-` `=` | Đổi độ rộng |
| `Super+F`, `Super+Shift+F` | Phóng rộng, toàn màn hình |
| `Super+V` | Cho cửa sổ nổi |
| `Super+Tab` | Chọn tầng trên tháp (xem dưới) |
| `Super+O` | Nhìn mọi cửa sổ cùng lúc, kéo thả được |
| `Super+Shift+S` | Chụp một vùng màn hình |
| `Super+Shift+R` | Quay màn hình; bấm lần nữa để dừng |

**Tháp (`Super+Tab`):** mỗi workspace là một tầng, tầng cao nằm trên, kèm tên chương trình đang đứng trước. Mỗi màn hình là một
block riêng, có vạch ngăn ở giữa. `↑` `↓` chọn tầng, `←` `→` chọn cửa sổ trong tầng, `Enter` để đi, `Esc` hoặc `Super+Tab` để
đóng; bấm chuột vào một tầng là đi luôn. Hình người nhỏ là tầng bạn đang đứng, huy hiệu đỏ và dấu `!` là có cửa sổ đang gọi bạn.
Mặt trăng mang đúng pha trăng hôm nay.

## 5. Thanh trên cùng

Khi không có cửa sổ, thanh lui đi, chỉ còn số tầng và ngày.

- **Số tầng:** mang tên chương trình của cửa sổ đang đứng trước ở tầng đó, tầng trống chỉ có số; bấm để chuyển tầng.
- **Phong bì có số:** tin chưa đọc.
- **EN / VI / JA:** bộ gõ đang dùng, bấm để đổi.
- **Hai bảng số:** trên là CPU và pin, dưới là RAM và âm lượng. Số đỏ là đang nguy: CPU hoặc RAM từ 90%, pin dưới 20% mà chưa cắm sạc. `MAX` là pin đầy. Lăn chuột trên `VOL` để chỉnh âm lượng.
- **Ngày và mặt trăng:** bấm để mở lịch. Mặt trăng là pha trăng thật của hôm nay.

**Quay màn hình (`Super+Shift+R`):** quay trọn màn hình bạn đang dùng, kèm âm thanh đang phát ra loa lúc bắt đầu. Trong phim không
có tiếng micro, nhưng có ô đỏ đếm giờ trên thanh; bấm vào ô đó cũng là dừng. Phim nằm trong thư mục Videos, tên
`P3R-<ngày>_<giờ>.mkv`; bấm vào tin báo cuối cùng để mở. Rút màn hình hoặc đĩa còn dưới 500 MB thì tự dừng và giữ phần đã quay.
Cần gói `wf-recorder`. Màn hình đứng yên thì gần như không tốn máy; cảnh động thì tốn khoảng một đến hai nhân CPU.

## 6. Tin nhắn

Tin mới trượt ra như một dòng trong màn MAIL của game. Người gửi tô xanh ngọc, ứng dụng tô xanh nhạt, tin khẩn tô đỏ và ở lại tới khi bạn đóng. Bấm chuột trái để mở, chuột phải để bỏ.

| Phím | Việc |
|---|---|
| `Super+N` | Mở hộp thư |
| `Enter`, `Del`, `Shift+Del` | Mở, đóng, đóng hết |
| `M` hoặc `Super+Shift+N` | Im lặng: chỉ đếm, không hiện ra |

## 7. Gõ tiếng Việt và tiếng Nhật

Cần Fcitx5 với Unikey (hoặc Lotus) và Mozc (hoặc Anthy). Cài bằng `scripts/setup.sh --typing`; không có tuỳ chọn này thì setup bỏ qua chúng.

| Phím | Việc |
|---|---|
| `Super+BackSpace` | Đổi lần lượt Anh, Việt, Nhật |
| `Super+Alt+Space` | Sang thẳng tiếng Việt |
| `Super+Shift+Space` | Sang thẳng tiếng Nhật |

## 8. Khóa, nửa đêm và ngày mới

- **PRESS ANY BUTTON:** hiện khi khóa hoặc khi máy ngủ. Gõ thẳng mật khẩu, chữ đầu tiên đã được tính. Máy không tự khóa khi để yên.
- **Dark Hour:** từ 0 đến 1 giờ sáng mọi thứ chuyển xanh lá, tin nhắn chỉ được đếm.
- **Đổi ngày:** chạy ở lần mở khóa đầu tiên của ngày mới; bấm phím bất kỳ để bỏ qua.

Muốn xem ngay: `p3r-niri-session --midnight` và `p3r-niri-session --day-change`.

## 9. Màn hình

**Equip › Displays** (`Super+S` rồi `Tab`) chỉnh từng màn hình:

- **All screens** và phím độ sáng giảm mọi màn theo cùng tỷ lệ. Laptop 80%, màn ngoài 40% sẽ thành 40% và 20%, tăng lại thì về đúng 80% và 40%.
- **Screen** chọn màn hình cho bốn dòng bên dưới: **Brightness** riêng, **Refresh rate**, **Resolution**, **Scaling**.
- Với ba dòng cuối, `←` `→` để chọn, `Enter` để thử. `Enter` lần nữa là giữ, kể cả sau khi đăng nhập lại; bấm `Escape` hoặc để 15 giây không trả lời thì hình cũ quay lại.
- **Night light:** `Enter` bật tắt, `←` `→` chỉnh độ ấm.

Độ sáng màn ngoài cần `ddcutil` và mục DDC/CI bật trong menu của chính màn hình; thiếu thì dòng đó ghi *Fixed*. Night light cần `wlsunset`. `setup.sh` cài cả hai.

`Super+P` chọn mở rộng, nhân đôi, chỉ laptop hay chỉ màn ngoài. Màn ngoài nằm bên phải laptop; muốn khác thì thêm khối `output` vào `~/.config/p3r-desktop/niri.kdl`:

```kdl
output "HDMI-A-1" {
    scale 1.25
    position x=-2560 y=0
}
```

| Tỉ lệ | Menu, thanh trên, hộp thư |
|---|---|
| 16:9 | Đúng như game |
| 16:10, 3:2, 5:4 | Đủ nội dung, các mảng màu kéo dài lên trên và xuống dưới |
| 21:9 | Đủ nội dung ở giữa, các mảng màu kéo dài sang hai bên; thấy thêm phần thân Makoto mà game giấu ngoài khung |
| Màn dọc | Dùng được, menu nhỏ và nằm giữa; ở màn khóa Makoto lệch ra ngoài một nửa |

Đã thử bằng ảnh chụp ở 1280×1024, 1366×768, 1920×1080, 1920×1200, 2256×1504, 3440×1440 và 1080×1920.

## 10. Card đồ họa

Menu tự chọn card theo thứ tự Intel, AMD, NVIDIA. Máy có hai card thì card tiết kiệm điện được dùng, card NVIDIA được ngủ.

| Máy | Card được dùng | Đã thử |
|---|---|---|
| Intel + NVIDIA | Intel | Dùng hằng ngày trên một laptop |
| Chỉ Intel | Intel | Như trên |
| Chỉ NVIDIA | NVIDIA | Menu vẽ trên RTX 3050 giống hệt Intel; chưa có ai dùng cả phiên trên máy chỉ có NVIDIA |
| Chỉ AMD | AMD | Menu chạy không lỗi qua driver AMD của Linux trên bảy đời card giả lập, từ RX 400 đến RX 7000; chưa có card thật nào hiện hình |
| AMD + NVIDIA | AMD | Chưa thử trên máy thật |
| Máy ảo, không có card | Phần mềm, phải tự chọn | Menu và desktop chạy được, chậm |

Xem đang dùng card nào: `p3r-daemon gpu`. Muốn chọn khác, ghi một từ `intel`, `amd`, `nvidia` hoặc `software` vào file rồi đăng nhập lại:

```bash
echo nvidia > ~/.config/p3r-desktop/gpu
```

Nên đổi khi màn hình cắm vào card NVIDIA mà menu giật hoặc không hiện. Game và ứng dụng nặng vẫn chạy trên NVIDIA bằng `prime-run`.

## 11. Tùy chỉnh

Mọi file nằm trong `~/.config/p3r-desktop/`, không file nào bắt buộc.

| File | Để |
|---|---|
| `niri.kdl` | Phím, luật cửa sổ, vị trí màn hình của riêng bạn |
| `keys.kdl` | Do trang Shortcuts ghi ra, đừng sửa tay |
| `startup.sh` (chạy được) | Ứng dụng mở cùng lúc đăng nhập |
| `keybindings.json` | Phím bên trong menu, xem [keybindings.md](keybindings.md) |
| `quests.json` | Việc cần làm: `[{"title": "Mua thuốc", "detail": "Hiệu Aohige", "done": false}]` |
| `calendar.json` | Ghi chú trong lịch: `[{"date": "2026-12-31", "title": "Đi chùa"}]` |
| `gpu` | Card đồ họa, mục 10 |

Menu chạy tốn máy hoặc nóng: vào **Config › Menu**, đổi Animation sang Balanced hoặc Reduced.

## 12. Cập nhật và gỡ

```bash
scripts/setup.sh --update              # lấy bản mới, rồi đăng xuất và đăng nhập lại
scripts/setup.sh --check               # xem còn thiếu gì
sudo scripts/uninstall-session.sh      # gỡ, không đụng tới desktop khác
```

## 13. Khi có lỗi

| Gặp | Làm |
|---|---|
| Menu không mở | `p3r-daemon gpu` cho biết card có dùng được không; nhật ký ở `~/.local/state/p3r-desktop/daemon.log` |
| Thanh trên hoặc hình nền biến mất | Nhật ký ở `~/.local/state/p3r-desktop/shell.log`; đăng xuất rồi vào lại |
| Kẹt ở màn khóa | `Ctrl+Alt+F3`, đăng nhập bằng chữ, `systemctl reboot`. Việc chưa lưu sẽ mất |
| Màn đăng nhập hỏng | `Ctrl+Alt+F3`, xóa `/etc/sddm.conf.d/40-p3r-login.conf` và `20-p3r-sddm.conf`, rồi `sudo systemctl restart sddm` |
| `startup.sh` làm hỏng phiên | Mở console chữ (`Ctrl+Alt+F3`), chạy `mv ~/.config/p3r-desktop/startup.sh ~/.config/p3r-desktop/startup.sh.off` rồi đăng nhập lại |
| Chữ cái vuông thay cho hình | Chạy lại `python3 scripts/build-hud.py`, hoặc nạp file asset mới bằng `setup.sh --assets` |
