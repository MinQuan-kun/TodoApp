# Miku Todo cho Android

Ứng dụng dùng Android System WebView để mở bản HTTPS của TodoApp. Cần Internet và WebView được cập nhật. Dữ liệu công việc dùng chung với Web qua tài khoản TodoApp. Trạng thái đăng nhập và tùy chọn giao diện được lưu riêng trên thiết bị. Ứng dụng chỉ yêu cầu quyền Internet.

## Build

Cài PowerShell 7.4+, JDK 17+ và Android SDK với Platform 36 và Build Tools 36.0.0. Đặt biến ANDROID_HOME trỏ đến SDK. Từ thư mục gốc chạy lệnh sau để tạo target/android/unsigned.apk.

    pwsh -File mobile/android/build.ps1

Để ký trên Windows, chỉ chạy init-signing.ps1 một lần khi tạo ứng dụng mới. Máy phát hành đã có khóa thì bỏ qua bước khởi tạo.

    pwsh -File mobile/android/init-signing.ps1
    pwsh -File mobile/android/build.ps1 -Sign

Khóa nằm trong %LOCALAPPDATA%/TodoApp/AndroidSigning, mật khẩu được bảo vệ bằng Windows DPAPI. Sao lưu an toàn khóa và mật khẩu trong kho bí mật trước khi chuyển máy. Tệp password.xml chỉ dùng được với tài khoản Windows và máy gốc. Các bản nâng cấp phải dùng lại khóa cũ và tăng versionCode trong AndroidManifest.xml.

## Phát hành

Đổi versionName và versionCode, ký APK rồi ghi SHA-256 vào .github/releases/android-vX.Y.Z.md. Đẩy mã nguồn và ghi chú lên main. Tạo một commit riêng từ main chỉ bổ sung tệp đã ký mobile/android/TodoApp_X.Y.Z_android.apk bằng git add -f và gắn tag android-vX.Y.Z cho commit này. Chỉ đẩy tag, giữ tệp APK ngoài lịch sử main. GitHub Actions biên dịch mã nguồn, kiểm tra chữ ký và phiên bản, cài thử trên Android 15 rồi phát hành với --latest=false để giữ đường dẫn updater Windows.
