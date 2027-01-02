<h1 align="center">P3R Linux rice</h1>

<p align="center">
  Camp Menu của <i>Persona 3 Reload</i>, dùng được như một desktop Linux thật.<br>
  Một phiên <a href="https://github.com/YaLTeR/niri">niri</a> có menu, thanh trên, màn khoá và màn đăng nhập riêng, viết bằng Rust, Vulkan và QML.
</p>

<p align="center">
  <a href="https://p3r.minhthuan.dev/"><b>Dùng thử trên web</b></a> ·
  <a href="https://github.com/AtelierMizumi/p3r-linux-rice/releases/latest"><b>Xem phim</b></a> ·
  <a href="#cài-đặt"><b>Cài đặt</b></a> ·
  <a href="docs/HUONG-DAN.md">Hướng dẫn</a> ·
  <a href="docs/SHOWCASE.md">Toàn bộ ảnh</a> ·
  <a href="README.md">English</a>
</p>

![Camp Menu mở trên desktop, rồi các trang mở ứng dụng, thiết bị, cửa sổ và tình trạng máy](docs/screenshots/2027-01-tour.webp)

> [!IMPORTANT]
> **Bạn cần có bản Persona 3 Reload của riêng mình.** Repo không chứa file nào của game; script dựng chúng từ bản game của bạn. Đây là dự án fan không chính thức, không liên quan đến ATLUS, SEGA hay Microsoft.

## Mỗi trang dùng để làm gì

<kbd>Super</kbd>+<kbd>Space</kbd> mở menu. Mỗi mục là một phần của desktop, và sáu trang có thêm một lớp phía sau.

| Trang | Trên desktop này | Xem kỹ hơn |
|---|---|---|
| **Skill** | Mở ứng dụng, tìm cửa sổ và cài đặt | |
| **Item** | Lịch sử clipboard, file gần đây, các thư mục | <kbd>Space</kbd> cho xem ảnh, chữ, code hoặc màu, rồi chép, mở hoặc lưu |
| **Equip** | Loa, micro, màn hình, Bluetooth | <kbd>I</kbd> mở trang của một thiết bị: âm lượng, định dạng, pin, độ phân giải |
| **Persona** | Cửa sổ và workspace đang mở. Mỗi chương trình có một Persona riêng | <kbd>Space</kbd> cho biết chương trình dùng bao nhiêu máy, kèm tám việc làm được với cửa sổ |
| **Stats** | Tình trạng máy, đọc lại mỗi giây | <kbd>Enter</kbd> mở thẻ của từng phần |
| **Quest** | Việc cần làm, dịch vụ chạy nền, gói cập nhật | <kbd>I</kbd> mở trang của một việc hoặc dịch vụ; bật, dừng, khởi động lại ngay ở đó |
| **Social Link** | Wi-Fi, VPN, WARP, Bluetooth | <kbd>Space</kbd> mở trang của một kết nối, sóng tính thành rank 1 đến 10 |
| **Calendar** | Lịch hẹn và số ngày tới đêm trăng tròn | |
| **System** | Khoá, ngủ, đăng xuất, khởi động lại, tắt máy | <kbd>Enter</kbd> ở Config: chuyển động, âm thanh, night light, touchpad, bàn phím, nguồn |

| | |
|---|---|
| ![Stats: tám phần của máy xếp như danh sách đội](docs/screenshots/2027-01-stats.jpg) | ![Thẻ của một phần, có chân dung](docs/screenshots/2027-01-stats-card.jpg) |
| ![Persona: trang của một cửa sổ](docs/screenshots/2027-01-persona-card.jpg) | ![Social Link: một kết nối với lá bài của nó](docs/screenshots/2027-01-link-card.jpg) |
| ![Equip: trang của một bộ loa](docs/screenshots/2027-01-equip-card.jpg) | ![Item: một ảnh trong clipboard](docs/screenshots/2027-01-item-card.jpg) |
| ![Quest: một dịch vụ bị lỗi và nút bật lại](docs/screenshots/2027-01-quest-card.jpg) | ![Config với sáu nhóm cài đặt](docs/screenshots/2027-01-config.jpg) |

Ngoài menu: <kbd>Super</kbd>+<kbd>Tab</kbd> hiện các workspace thành tầng của Tartarus, thông báo đến như thư trong game, màn khoá là màn hình tiêu đề, và mỗi phiên ở màn đăng nhập là một ô save.

## Desktop chạy theo giờ của game

| ![Cửa sổ lớp học ban ngày, ngoài kia là cây anh đào](docs/screenshots/2026-12-day.jpg) | ![Cũng cửa sổ đó buổi tối, nhân vật chính đứng trước mặt trăng](docs/screenshots/2027-01-evening.jpg) | ![Cũng cửa sổ đó chuyển xanh lá trong Dark Hour](docs/screenshots/2027-01-dark-hour.jpg) |
|---|---|---|
| **6:00 đến 17:00.** Cây anh đào ngoài cửa sổ | **Từ 17:00.** Trăng lên sau lưng nhân vật chính | **0:00 đến 1:00.** Dark Hour: mọi thứ chuyển xanh lá, thông báo chỉ được đếm |

## Trước khi cài

| | |
|---|---|
| **Desktop hiện tại** | Giữ nguyên. Đây là thêm một phiên ở màn đăng nhập; Plasma và `~/.config/niri` không bị đổi. Riêng màn đăng nhập sẽ mang giao diện P3R, trừ khi bạn dùng `--no-login-theme` |
| **Đồ hoạ** | Card có Vulkan. Dùng hằng ngày trên Intel Iris Xe, menu vẽ 60 khung hình/giây trên màn 60 Hz. [AMD và NVIDIA đã thử tới đâu](docs/GUIDE.md#10-graphics-cards) |
| **Laptop hai card** | Menu dùng card Intel hoặc AMD, để card NVIDIA ngủ |
| **Bộ nhớ** | Tiến trình menu bắt đầu ở khoảng 290 MB và giữ 420 đến 510 MB sau khi đã mở hết các trang. Khi đóng, nó không vẽ gì |
| **Ổ đĩa** | Khoảng 900 MB cho asset sau khi dựng xong |
| **Công sức** | Lâu nhất là dựng asset: cần file game, .NET và Blender. Sau đó các máy khác của bạn chỉ cần file đã dựng |

## Cài đặt

**1. Tải mã nguồn.**

```bash
git clone https://github.com/AtelierMizumi/p3r-linux-rice
cd p3r-linux-rice
```

**2. Dựng asset** từ bản game của bạn: [hướng dẫn asset](docs/install-assets.md).

**3. Cài desktop.** `setup.sh` cài gói, build menu và thêm phiên đăng nhập. Script hỏi trước khi bắt đầu, và chỉ dùng `sudo` cho phần gói và phiên đăng nhập.

```bash
scripts/setup.sh --check      # không bắt buộc: cho biết còn thiếu gì, không đổi gì
scripts/setup.sh
```

**4. Đăng xuất** rồi chọn **P3R Desktop (Niri)**.

<details>
<summary><b>Tuỳ chọn của setup.sh</b></summary>

| Tuỳ chọn | Tác dụng |
|---|---|
| `--check` | Cho biết còn thiếu gì, không thay đổi gì |
| `--dry-run` | Chỉ in ra các lệnh, không chạy |
| `--typing` | Cài thêm bộ gõ tiếng Việt và tiếng Nhật, khoảng 330 MB |
| `--no-login-theme` | Giữ nguyên màn hình đăng nhập |
| `--boot-menu` | Đổi luôn giao diện menu khởi động Limine |
| `--no-packages` | Không cài gói nào; các chương trình phải có sẵn |

</details>

<details>
<summary><b>Một máy khác của bạn đã chạy rice này</b></summary>

```bash
# trên máy đang chạy
scripts/setup.sh --export-assets ~/p3r-assets.tar.gz

# trên máy mới, sau khi chép file đó sang và clone repo
scripts/setup.sh --assets ~/p3r-assets.tar.gz
```

File này chứa một phần của game: chỉ giữ cho riêng bạn.

</details>

### Đã thử ở đâu

| Distro | Tình trạng |
|---|---|
| Arch, CachyOS và họ hàng | Đã thử từ container trắng; dùng hằng ngày trên CachyOS |
| Fedora | Đã thử từ container trắng (Fedora 45) |
| openSUSE Tumbleweed | Đã thử từ container trắng, theo cùng cách |
| Debian testing, Ubuntu | Kho không có `niri`: cài nó trước rồi chạy setup |
| Khác | Tự cài các chương trình rồi dùng `--no-packages` |

Container không có màn hình đăng nhập, nên việc đăng nhập thật mới chỉ thử trên CachyOS. Hệ thống có `/usr` chỉ đọc, như Fedora Silverblue, không được hỗ trợ.

## Những phím đầu tiên

| Phím | |
|---|---|
| <kbd>Super</kbd>+<kbd>Space</kbd> | Menu. Mũi tên để đi, <kbd>Enter</kbd> chọn, <kbd>Esc</kbd> lùi, gõ chữ để tìm |
| <kbd>Super</kbd>+<kbd>D</kbd> | Mở ứng dụng theo tên |
| <kbd>Super</kbd>+<kbd>Enter</kbd> | Terminal |
| <kbd>Super</kbd>+<kbd>Q</kbd> | Đóng cửa sổ |
| <kbd>Super</kbd>+<kbd>Tab</kbd> | Các tầng của Tartarus |
| <kbd>Super</kbd>+<kbd>N</kbd> | Thông báo |
| <kbd>Super</kbd>+<kbd>/</kbd> | Mọi phím còn lại, và chỗ để đổi phím |

## Câu hỏi thường gặp

<details>
<summary><b>Chỉ lấy menu để dùng trên Hyprland hoặc Sway được không?</b></summary>

Hiện thì chưa. Menu là một chương trình layer-shell, nhưng cửa sổ, workspace và màn hình đều đọc từ niri, và nó chưa được thử ở nơi khác.

</details>

<details>
<summary><b>Cho tôi xin asset được không?</b></summary>

Không. Chúng thuộc về game. Setup lấy từ bản game của bạn, còn file xuất ra là để dùng cho các máy của chính bạn.

</details>

<details>
<summary><b>Cập nhật và gỡ thế nào?</b></summary>

```bash
scripts/setup.sh --update               # xong thì đăng xuất rồi vào lại
sudo scripts/uninstall-session.sh       # các desktop khác giữ nguyên
```

Gói đã cài và asset trong `~/.local/share/p3r-desktop` vẫn còn cho đến khi bạn tự xoá.

</details>

<details>
<summary><b>Có chỗ không chạy</b></summary>

`p3r-daemon gpu` cho biết đang dùng card nào, log nằm trong `~/.local/state/p3r-desktop/`. Hướng dẫn có [bảng sự cố và cách xử lý](docs/HUONG-DAN.md).

</details>

## Làm ra thế nào

Menu là một chương trình Rust vẽ bằng Vulkan trên một layer của Wayland. Makoto là model của chính game, với toon shading và animation của game. Bố cục, hình khối và nhịp chuyển động đọc từ file đã trích; phần file không có thì đo từ video và ghi lại trong [`data/measured/`](data/measured/reference-frames.json), còn những gì chưa biết thì nằm trong [`data/unknown.json`](data/unknown.json). Thanh trên, màn khoá và hình nền dùng Quickshell, màn đăng nhập là một theme SDDM.

Vài trang không có bản gốc trong game, vì S.E.E.S. không phải quản lý clipboard hay tai nghe Bluetooth. Những trang đó được ghép từ hình khối và hình ảnh của chính game.

[Phát triển rice](docs/DEVELOPMENT.md) · [Phiên và màn đăng nhập](docs/install-session.md) · [Menu khởi động Limine](docs/install-limine.md) · [Mọi phím tắt](docs/keybindings.md) · [Menu của game trên web](https://p3r-menu.minhthuan.dev/)

## Giấy phép

Mã nguồn theo giấy phép [MIT](LICENSE). *Persona 3 Reload* và mọi thứ trích từ game thuộc về chủ sở hữu (ATLUS / SEGA / Microsoft) và không có trong repo.
