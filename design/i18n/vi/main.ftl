# Chuỗi giao diện WiseMann — Tiếng Việt (vi). Cú pháp Fluent: https://projectfluent.org
# Giọng văn: rõ ràng, ngắn gọn, bình tĩnh. Chỉ viết hoa chữ đầu câu. Không dùng dấu chấm than.
# Ghi chú cho người dịch: giữ nguyên tên riêng (WiseMann, LM Studio, Ollama, OCR, MCP).

app-name = WiseMann
app-tagline = Hỏi tài liệu của bạn. Nhận câu trả lời có trích dẫn. Không gì rời khỏi máy tính của bạn.

## Thanh bên
nav-collections = Bộ sưu tập
nav-new-collection = Bộ sưu tập mới
nav-history = Lịch sử
nav-templates = Mẫu
nav-settings = Cài đặt
nav-collapse = Thu gọn thanh bên
nav-expand = Mở rộng thanh bên
status-offline = Ngoại tuyến · không gì rời khỏi thiết bị này
status-model = Mô hình
status-indexed = Đã lập chỉ mục { $count } tệp

## Hỏi
ask-placeholder = Hỏi về các tệp trong { $collection }
ask-send = Hỏi
ask-stop = Dừng
ask-searched = Đã tìm trong { $count } tài liệu
ask-thinking = Đang đọc tài liệu của bạn…
ask-not-found-title = Không tìm thấy trong tài liệu của bạn
ask-not-found-body = Không có đoạn nào trong { $collection } trả lời câu này. WiseMann chỉ trả lời từ các tệp của bạn. Hãy thử từ khác, hoặc thêm tệp có liên quan.
ask-strict-on = Trích dẫn nghiêm ngặt: bật
ask-careful-on = Kỹ lưỡng: bật
ask-careful-off = Kỹ lưỡng: tắt
ask-careful-d = Kiểm tra lại từng câu trả lời với các đoạn trích dẫn trước khi hiển thị. Chậm hơn vài giây; tắt để trả lời nhanh hơn nhưng có thể chấp nhận tiền đề sai trong câu hỏi.
set-careful = Chế độ kỹ lưỡng
set-careful-d = Kiểm tra lại từng câu trả lời với các đoạn trích dẫn trước khi hiển thị. Chậm hơn vài giây. Tắt để trả lời nhanh hơn nhưng có thể chấp nhận tiền đề sai trong câu hỏi.
ask-compare = So sánh song song
ask-export = Xuất kèm trích dẫn
ask-copy = Sao chép
ask-copied = Đã sao chép
ask-filter-type = Mọi loại tệp
ask-filter-date = Mọi thời gian
sources-title = Nguồn
source-open = Mở tại đoạn này
source-page = Trang { $page }
source-recognised = Nhận dạng từ bản quét, có thể có lỗi
source-missing = { $count } tài liệu không có điều khoản phù hợp

## Bộ sưu tập
collection-files = { $count } tệp
collection-passages = { $count } đoạn
collection-updated = Cập nhật { $when }
collection-add = Thêm thư mục hoặc tệp
collection-reindex = Lập chỉ mục lại tất cả
collection-delete = Xóa bộ sưu tập
collection-delete-confirm = Xóa { $name }? Tệp của bạn vẫn giữ nguyên; chỉ chỉ mục bị xóa.
collection-rename = Đổi tên
source-folder = Thư mục, gồm cả thư mục con
source-file = Một tệp
source-watching = Theo dõi
status-up-to-date = Đã cập nhật
status-updating = Đang cập nhật
status-needs-ocr = { $count } trang cần OCR
status-failed = Không đọc được
status-unsupported = Loại tệp không được hỗ trợ
indexing-progress = Đang lập chỉ mục { $count } tệp đã thay đổi
indexing-paused = Đã tạm dừng lập chỉ mục
connect-title = Kết nối nguồn
connect-body = Trình kết nối sao chép tệp vào chỉ mục cục bộ của bộ sưu tập này. Tài liệu của bạn không bao giờ được tải lên đâu cả.

## Bắt đầu
onboarding-welcome-title = Tài liệu của bạn, được trả lời riêng tư
onboarding-welcome-body = WiseMann đọc các tệp bạn chọn và trả lời câu hỏi về chúng, kèm trích dẫn cho từng ý. Ứng dụng chạy trên máy tính này và hoạt động ngoại tuyến.
onboarding-start = Bắt đầu
onboarding-models-title = Chọn mô hình phù hợp với máy tính này
onboarding-models-body = WiseMann đã kiểm tra phần cứng của bạn. Sau khi tải xong, không cần kết nối internet.
onboarding-recommended = Đề xuất
onboarding-too-big = Cần khoảng { $gb } GB bộ nhớ. Mô hình sẽ chạy chậm trên máy này.
onboarding-download = Tải xuống và tiếp tục
onboarding-use-existing = Đã dùng LM Studio hoặc Ollama? Kết nối thay vì tải
onboarding-first-collection-title = Tạo bộ sưu tập đầu tiên
onboarding-first-collection-body = Bộ sưu tập là một nhóm thư mục mà bạn đặt câu hỏi, như "Hợp đồng 2026" hoặc "Chính sách nhân sự".
onboarding-choose-folder = Chọn thư mục
onboarding-done = Bắt đầu hỏi

## Mô hình
models-title = Mô hình AI
models-answer = Mô hình trả lời
models-search = Mô hình tìm kiếm
models-backend = Công cụ chạy
backend-builtin = Tích hợp sẵn (llama.cpp)
backend-lmstudio = LM Studio
backend-ollama = Ollama
backend-openai = Máy chủ khác tương thích OpenAI
model-download = Tải xuống
model-downloading = Đang tải { $percent }%
model-loaded = Đã nạp
model-unload = Gỡ khỏi bộ nhớ
model-remove = Xóa
model-speed = ~{ $wps } từ/giây
model-size = { $gb } GB

## Cài đặt
settings-general = Chung
settings-appearance = Giao diện
settings-privacy = Quyền riêng tư
settings-shortcuts = Phím tắt
settings-about = Giới thiệu
theme-light = Sáng
theme-dark = Tối
theme-system = Theo hệ thống
language = Ngôn ngữ
privacy-encrypt = Mã hóa bộ sưu tập
privacy-encrypt-desc = Khóa được lưu trong chuỗi khóa của hệ thống
privacy-strict = Chỉ trả lời khi có trích dẫn
privacy-strict-desc = Báo "không tìm thấy" thay vì đoán
privacy-network = Cho phép truy cập mạng
privacy-network-desc = Chỉ dùng để tải mô hình và cho các trình kết nối bạn bật
privacy-telemetry = Gửi dữ liệu sử dụng ẩn danh
privacy-telemetry-desc = Tắt. WiseMann không gửi gì trừ khi bạn bật mục này.
api-local = API cục bộ và MCP
api-local-desc = Cho phép các công cụ khác trên máy này hỏi bộ sưu tập của bạn. Chỉ lắng nghe trên localhost.

## Lỗi và trạng thái
error-model-missing-title = Chưa nạp mô hình
error-model-missing-body = Tải một mô hình hoặc kết nối LM Studio hay Ollama để bắt đầu hỏi.
error-out-of-memory = Mô hình đã hết bộ nhớ. Hãy thử mô hình nhỏ hơn hoặc đóng bớt ứng dụng khác.
error-file-locked = { $file } đang mở trong ứng dụng khác. WiseMann sẽ thử lại khi tệp được đóng.
error-disk-full = Không đủ dung lượng đĩa để tải xong. Hãy giải phóng { $gb } GB rồi thử lại.
error-backend-unreachable = Không kết nối được { $backend } tại { $url }. Ứng dụng đó có đang chạy không?
action-retry = Thử lại
action-cancel = Hủy
action-save = Lưu
action-close = Đóng
action-learn-more = Tìm hiểu thêm
empty-collections-title = Tạo bộ sưu tập đầu tiên
empty-collections-body = Thêm một thư mục tài liệu và hỏi bất cứ điều gì về chúng.
empty-history-title = Chưa có câu hỏi nào
empty-history-body = Các câu hỏi của bạn sẽ xuất hiện ở đây để bạn quay lại câu trả lời và nguồn của nó.

## Agents and command line
action-system_info-desc = Hiển thị chip, bộ nhớ và dung lượng ổ đĩa trống của máy Mac này.
action-agent_status-desc = Cho biết các ứng dụng khác và dòng lệnh có được dùng WiseMann hay không.
cli-agent-access-off = Các ứng dụng khác và dòng lệnh chưa thể dùng WiseMann. Hãy bật trong Cài đặt › Trợ lý và dòng lệnh.
cli-not-running = WiseMann chưa chạy. Hãy mở ứng dụng, hoặc khởi động bằng lệnh: wisemann daemon
cli-status-on = WiseMann đang chạy. Phiên bản { $version }.
cli-denied = WiseMann không cho phép thao tác đó. Hãy kiểm tra Cài đặt › Trợ lý và dòng lệnh.

action-settings_get-desc = Hiển thị cài đặt của WiseMann.
action-update_status-desc = Cho biết đã có phiên bản WiseMann mới hơn chưa. Chỉ khi bật "Kiểm tra cập nhật"; hỏi GitHub tối đa một lần mỗi ngày và không tải gì về.
action-settings_set-desc = Thay đổi cài đặt, ví dụ giao diện hoặc ngôn ngữ. WiseMann sẽ hỏi bạn trước.
action-agent_client_list-desc = Liệt kê các ứng dụng và tập lệnh đã kết nối, và cho biết bạn đã duyệt hay chưa.
action-agent_activity_list-desc = Hiển thị hoạt động gần đây của các ứng dụng khác: lúc nào, ứng dụng nào, thao tác nào và kết quả ra sao. Không bao giờ có nội dung tài liệu của bạn.
action-agent_client_approve-desc = Duyệt một ứng dụng để nó dùng được WiseMann.
action-agent_client_remove-desc = Gỡ quyền đã duyệt của một ứng dụng.
action-agent_activity_clear-desc = Xóa danh sách hoạt động gần đây.
action-confirmation_list-desc = Liệt kê các thao tác đang chờ bạn trả lời.
action-confirmation_answer-desc = Cho phép hoặc từ chối một thao tác đang chờ bạn trả lời.
cli-client-approved = đã duyệt
cli-client-waiting = đang chờ bạn duyệt
cli-no-clients = Chưa có ứng dụng nào kết nối.
cli-no-activity = Chưa có gì.
cli-settings-changed = Đã thay đổi.
cli-update-off = Kiểm tra cập nhật đang tắt. Bật "Kiểm tra cập nhật" trong Cài đặt để dùng.
cli-update-available = Đã có WiseMann { $latest } (bạn đang dùng { $current }): { $url }
cli-update-current = WiseMann { $current } là phiên bản mới nhất.
cli-update-unknown = Chưa có thông tin cập nhật. Kiểm tra truy cập mạng rồi thử lại.
cli-update-failed = Không kiểm tra được cập nhật: { $why }

## Language names (the same in every language)
lang-name-en = English
lang-name-vi = Tiếng Việt

# M2: bộ sưu tập và nguồn
action-collection_list-desc = Liệt kê các bộ sưu tập cùng số tệp, số đoạn và tiến độ lập chỉ mục.
action-collection_create-desc = Tạo một bộ sưu tập trống để chứa thư mục và tệp.
action-collection_rename-desc = Đổi tên một bộ sưu tập.
action-collection_delete-desc = Xóa một bộ sưu tập cùng chỉ mục và lịch sử của nó. Tệp của bạn không bao giờ bị động đến.
action-collection_reindex-desc = Đọc lại các thư mục ngay bây giờ. Những tệp từng lỗi sẽ được thử lại.
action-collection_files-desc = Liệt kê các tệp trong bộ sưu tập cùng trạng thái (đã cập nhật, cần OCR, không đọc được) và lý do.
action-source_list-desc = Liệt kê các thư mục và tệp đã thêm vào bộ sưu tập.
action-source_add-desc = Thêm một thư mục (cùng mọi thứ bên trong) hoặc một tệp vào bộ sưu tập. Từ đó nó được đọc và luôn được cập nhật.
action-source_remove-desc = Ngừng dùng một thư mục hoặc tệp trong bộ sưu tập và xóa chỉ mục của nó. Bản thân tệp không bị động đến.
cli-no-collections = Chưa có bộ sưu tập nào. Tạo một bộ bằng `wisemann collection create <tên>`.
cli-no-files = Không có tệp nào.
cli-no-sources = Chưa thêm thư mục hay tệp nào.
cli-done = Xong.
cli-indexing-started = Đã thêm. Đang đọc tệp ở chế độ nền; xem tiến độ bằng `wisemann collection list`.
cli-collection-line = { $name }: { $files } tệp, { $passages } đoạn{ $pending ->
    [0] { "" }
   *[other] , còn { $pending } tệp đang được đọc
}

# M3: mô hình
action-catalog_list-desc = Liệt kê các mô hình WiseMann đề xuất, kèm dung lượng, bộ nhớ cần trên máy này và việc có chạy vừa hay không.
action-model_list-desc = Liệt kê các mô hình đã tải và đang tải cùng trạng thái và tiến độ.
action-model_download-desc = Tải một mô hình đề xuất (tiếp tục được nếu bị gián đoạn, kiểm tra bằng checksum). Cần cho phép truy cập mạng.
action-model_pause-desc = Tạm dừng một lượt tải. Chạy lại lệnh tải để tiếp tục từ chỗ đã dừng.
action-model_remove-desc = Xóa một mô hình đã tải khỏi máy này, hoặc hủy lượt tải của nó.
cli-no-models = Chưa tải mô hình nào. Xem `wisemann model catalog`.
cli-download-started = Đang tải ở chế độ nền; theo dõi bằng `wisemann model list`.

# M4: đặt câu hỏi
action-ask-desc = Đặt câu hỏi về một bộ sưu tập. Câu trả lời trích dẫn các đoạn mà nó dựa vào; nếu tài liệu của bạn không trả lời được, bạn nhận "không tìm thấy", không bao giờ là phỏng đoán.
action-thread_list-desc = Liệt kê các câu hỏi đã hỏi (cuộc trò chuyện), hoặc tìm kiếm theo nội dung đã hỏi hay đã trả lời.
action-document_view-desc = Vị trí của đoạn trích dẫn trong tệp (trang, mục) và nội dung đoạn. Dùng mã đoạn từ nguồn của một câu trả lời.
cli-document-page = trang { $page }
cli-recognised = nhận dạng từ bản quét
cli-document-missing = Tệp không còn ở vị trí đã lập chỉ mục.
action-thread_get-desc = Hiển thị một cuộc trò chuyện: mọi câu hỏi, câu trả lời và các nguồn được trích dẫn.
action-thread_delete-desc = Xóa một cuộc trò chuyện khỏi lịch sử.
cli-not-found = Không tìm thấy trong tài liệu của bạn.
cli-sources = Nguồn
cli-no-threads = Chưa có câu hỏi nào.
cli-removed-sentences = { $count ->
    [one] 1 câu đã bị lược bỏ vì không có nguồn nào chứng minh.
   *[other] { $count } câu đã bị lược bỏ vì không có nguồn nào chứng minh.
}

## Ask screen (M5)
ask-empty-title = Đặt câu hỏi đầu tiên
ask-empty-body = Nhập câu hỏi bên dưới. Mỗi câu trả lời đều cho biết nó đến từ đâu.
ask-error-generic = Đã có lỗi nên chưa có câu trả lời. Hãy thử lại.
ask-sources-empty = Nguồn của câu trả lời sẽ hiện ở đây.
source-file-changed = Tệp này đã thay đổi sau khi câu trả lời được viết.
nav-new-question = Câu hỏi mới

## Màn hình mô hình
nav-models = Mô hình AI
models-subtitle = Mọi thứ chạy trên máy tính này.
models-recommended = Nên dùng
models-installed = Đã cài
fit-slow = Chạy chậm trên máy này
fit-wont = Cần thêm bộ nhớ
model-paused = Đã tạm dừng
model-failed = Tải xuống thất bại
model-pause = Tạm dừng
models-memory = Cần khoảng { $gb } GB bộ nhớ
models-rerank = Mô hình xếp hạng lại
models-available = Phù hợp với máy này
models-col-model = Mô hình
models-col-role = Vai trò
models-col-size = Dung lượng
models-col-speed = Tốc độ trên máy này
models-col-status = Trạng thái
models-col-actions = Thao tác
role-answer = Trả lời
role-search = Trợ lý tìm kiếm
role-rerank = Xếp hạng lại
status-ready = Sẵn sàng
models-stat-memory = Bộ nhớ
models-stat-accel = Tăng tốc
models-stat-context = Ngữ cảnh
models-stat-disk = Dung lượng trống
models-context-value = { $k }k token
models-gb-total = { $gb } GB
nav-app = Ứng dụng

## Chân thanh bên
sb-model = Mô hình
sb-none = Chưa nạp
sb-indexed = Đã lập chỉ mục
sb-files = { $n } tệp

## Màn hình bộ sưu tập
col-back = Quay lại câu hỏi
col-meta = { $files } tệp · { $passages } đoạn
col-more = Thêm
col-reindex = Lập chỉ mục lại
col-add = Thêm thư mục hoặc tệp
col-add-folder = Thư mục
col-add-files = Tệp
col-tab-sources = Nguồn
col-tab-files = Tệp
col-indexing = Đang lập chỉ mục { $n } tệp đã thay đổi
col-progress = { $done }/{ $total } tệp
col-location = Vị trí
col-files = Tệp
col-watching = Theo dõi
col-status = Trạng thái
col-folder = Thư mục, gồm cả thư mục con
col-folder-flat = Thư mục
col-single = Một tệp
col-on = Bật
col-off = Tắt
col-updating = Đang cập nhật
col-uptodate = Đã cập nhật
col-needs-ocr = { $n } tệp cần OCR
col-remove-source = Gỡ
col-no-sources = Chưa có thư mục nào. Hãy thêm thư mục hoặc tệp để bắt đầu.
col-err-title = Không đọc được { $n } tệp
col-err-body = { $m } tệp còn lại đã được lập chỉ mục và vẫn trả lời bình thường.
col-file = Tệp
col-problem = Vấn đề
col-fix = Cách xử lý
col-p-encrypted = Có mật khẩu
col-f-encrypted = Lưu một bản không mật khẩu vào thư mục.
col-p-locked = Đang mở ở ứng dụng khác
col-f-locked = WiseMann sẽ thử lại khi ứng dụng kia đóng tệp.
col-p-unsupported = Không hỗ trợ loại tệp
col-f-unsupported = Xuất sang PDF hoặc Word.
col-p-ocr = Cần OCR
col-f-ocr = Không nhận dạng được chữ trong bản quét này.
col-p-failed = Không đọc được
col-f-failed = Thử lập chỉ mục lại bộ sưu tập.
col-del-menu = Xóa bộ sưu tập…
col-del-title = Xóa { $name }?
col-del-body = Tệp của bạn vẫn giữ nguyên; chỉ chỉ mục và các câu trả lời đã lưu bị xóa. Bạn có thể thêm lại thư mục sau.
col-del-btn = Xóa bộ sưu tập
col-new-title = Bộ sưu tập mới
col-new-name = Tên
col-create = Tạo
col-create-error = Không tạo được bộ sưu tập. Hãy kiểm tra tên chưa được dùng.
col-add-error = Không thêm được. Hãy kiểm tra thư mục hoặc tệp vẫn còn tồn tại.
col-manage = Quản lý

## Màn hình lịch sử
hist-search = Tìm câu hỏi
hist-today = Hôm nay
hist-yesterday = Hôm qua
hist-lastweek = Tuần trước
hist-earlier = Trước đó
hist-not-found = Không tìm thấy
hist-empty-title = Chưa có câu hỏi nào
hist-empty-body = Các câu hỏi và câu trả lời trước đây sẽ hiện ở đây.
hist-no-match = Không có kết quả phù hợp.

## Màn hình cài đặt
set-title = Cài đặt
set-sn-general = Chung
set-sn-privacy = Quyền riêng tư
set-sn-agents = Trợ lý AI & dòng lệnh
set-sn-about = Giới thiệu
set-theme = Chủ đề
set-theme-d = Theo hệ thống sẽ dùng cài đặt của máy tính.
set-lang-d = Câu trả lời theo ngôn ngữ của câu hỏi.
set-data = Thư mục dữ liệu
set-strict = Chỉ trả lời khi có trích dẫn
set-strict-d = Báo không tìm thấy thay vì đoán. Áp dụng cho bộ sưu tập mới.
set-net = Cho phép truy cập mạng
set-net-d = Để tải mô hình, và kiểm tra cập nhật nếu bạn bật.
set-update = Kiểm tra cập nhật
set-update-d = Tối đa một lần mỗi ngày, WiseMann hỏi GitHub số phiên bản mới nhất. Không gửi gì về bạn và không tự cài gì. Cần bật truy cập mạng.
update-available = Đã có WiseMann { $v }
update-open = Xem có gì mới
update-brew = Nếu cài bằng Homebrew, hãy chạy brew upgrade.
update-ok = WiseMann { $v } là phiên bản mới nhất.
update-failed = Không kiểm tra được cập nhật: { $why }
set-api = Trợ lý AI và dòng lệnh
set-api-d = Chọn ứng dụng nào được dùng WiseMann và được làm gì.
set-api-btn = Quản lý
set-about-ver = Phiên bản { $v }
set-about-body = Miễn phí và mã nguồn mở theo giấy phép Apache-2.0. Thuộc CraftMann: công cụ tinh tế cho những người sáng tạo.
set-about-oss = Bao gồm llama.cpp (MIT), LanceDB (Apache-2.0), Nunito, Nunito Sans và JetBrains Mono (OFL-1.1).
ag-master = Cho phép ứng dụng AI khác và dòng lệnh dùng WiseMann
ag-master-d = Các ứng dụng được duyệt có thể hỏi bộ sưu tập của bạn như chính bạn. Mọi thứ ở lại trên máy này, và bạn quyết định mỗi ứng dụng được làm gì.
ag-st-on = Sẵn sàng
ag-st-on-d = Đã duyệt { $n } ứng dụng · chỉ truy cập được từ máy Mac này
ag-st-off = Đang tắt
ag-st-off-d = Không ứng dụng nào khác truy cập được WiseMann.
ag-off-tip = Bật mục này để hỏi bộ sưu tập từ trợ lý AI như Claude Desktop, hoặc từ Terminal bằng lệnh wisemann. Bạn duyệt từng ứng dụng trước.
ag-connect = Kết nối ứng dụng
ag-c-ai = Trợ lý AI
ag-c-ai-d = Claude Desktop, Cursor và các ứng dụng khác. Dán đoạn này vào phần cài đặt của ứng dụng (một số ứng dụng gọi là máy chủ MCP).
ag-c-cli = Dòng lệnh
ag-c-cli-d = Hỏi từ Terminal hoặc script bằng lệnh wisemann.
ag-copy = Sao chép
ag-copied = Đã sao chép
ag-approved = Ứng dụng
ag-th-app = Ứng dụng
ag-th-may = Được phép làm
ag-th-last = Dùng lần cuối
ag-may-ask = Đặt câu hỏi
ag-may-read = Đặt câu hỏi, đọc đoạn văn
ag-waiting = Đang chờ bạn duyệt
ag-approve = Duyệt
ag-remove = Gỡ
ag-never = Chưa bao giờ
ag-approved-n = Ứng dụng mới sẽ hỏi bạn ở lần kết nối đầu tiên.
ag-read-label = Cho phép đọc đoạn văn
ag-activity = Hoạt động gần đây
ag-clear = Xóa hoạt động
ag-th-time = Thời gian
ag-th-action = Hành động
ag-th-result = Kết quả
ag-act-note = Nhật ký chỉ ghi lại việc đã xảy ra, không bao giờ lưu nội dung tài liệu. Lưu trong 30 ngày.
ag-act-empty = Chưa có gì.

## Xác nhận từ ứng dụng khác (FR-AGT-07)
confirm-title = { $client } xin dùng WiseMann
confirm-what = Nếu bạn cho phép, WiseMann sẽ:
confirm-privacy-title = Văn bản này sẽ rời khỏi WiseMann
confirm-privacy = { $client } sẽ nhận nội dung đoạn văn. Nếu ứng dụng đó dùng dịch vụ AI trực tuyến, văn bản có thể rời khỏi máy tính của bạn.
confirm-no = Không cho phép
confirm-always = Luôn cho phép
confirm-once = Cho phép một lần
confirm-foot = Bạn có thể đổi bất cứ lúc nào trong Cài đặt › Trợ lý AI & dòng lệnh.

## Lần đầu: Chào mừng, Mô hình, Bộ sưu tập đầu tiên (FR-ONB-01..07)
wel-by = của
wel-by-tag = Công cụ tinh tế cho những người sáng tạo
wel-title = Xin chào! Hãy hỏi tài liệu của bạn bất cứ điều gì
wel-body = WiseMann đọc các tệp bạn chọn và trả lời câu hỏi bằng lời dễ hiểu, chỉ rõ từng câu trả lời lấy từ đâu.
wel-p1 = Ở lại trên máy này
wel-p1d = Không tài khoản, không tải lên, không thu thập dữ liệu.
wel-p2 = Câu trả lời luôn có nguồn
wel-p2d = Bấm vào trích dẫn để xem đúng đoạn văn.
wel-p3 = Hoạt động ngoại tuyến
wel-p3d = Sau một lần tải mô hình, không cần internet.
wel-start = Bắt đầu
wel-foot = Miễn phí và mã nguồn mở · Apache-2.0 · Không cần tài khoản
onb-st1 = Chào mừng
onb-st2 = Mô hình
onb-st3 = Bộ sưu tập đầu tiên
onb-steps = Các bước thiết lập
onb-title = Chọn mô hình AI cho máy tính này
onb-body = Chúng tôi đã kiểm tra máy tính và chọn mô hình phù hợp nhất. Chỉ tải một lần; sau đó WiseMann hoạt động không cần internet.
onb-hw = Phần cứng phát hiện được
onb-chip = Chip
onb-answer-model = Mô hình AI để trả lời
onb-search-desc = bge-m3 · giúp tìm đúng đoạn văn bằng tiếng Anh và tiếng Việt
onb-total = Tổng { $gb } GB
onb-back = Quay lại
onb-dl = Tải xuống và tiếp tục
onb-coll-title = Thêm tài liệu đầu tiên của bạn
onb-coll-body = Chọn một thư mục. WiseMann đọc nó ngay trên máy này và luôn cập nhật. Không có gì được tải lên.
onb-coll-name = Tên bộ sưu tập
onb-coll-default = Tài liệu của tôi
onb-coll-choose = Chọn thư mục
onb-coll-skip = Bỏ qua
onb-coll-finish = Bắt đầu hỏi
onb-coll-chosen = Thư mục: { $path }
onb-dl-progress = Đang tải mô hình: { $percent }%
onb-dl-done = Các mô hình đã sẵn sàng.

## Mô hình: một danh sách
model-use = Dùng mô hình này
model-in-use = Đang dùng
model-resume = Tiếp tục
model-retry = Thử lại

## Trả lời theo thời gian thực và đã dừng (FR-ASK-02)
ask-checking = Đang kiểm tra từng câu với tài liệu của bạn…
ask-finding = Đang tìm nguồn…
ask-stopped = Đã dừng
ask-stopped-empty = Đã dừng trước khi có câu trả lời.

## Bảng bên phải: thẻ Nguồn và Lịch sử
panel-aria = Nguồn và lịch sử
panel-glance = Tổng quan
glance-files = Tệp
glance-passages = Đoạn
glance-types = Loại
glance-updated = Cập nhật
glance-manage = Quản lý bộ sưu tập
ago-now = Vừa xong
ago-min = { $n } phút trước
ago-hour = { $n } giờ trước
ago-day = { $n } ngày trước
hist-filter-label = Lọc lịch sử của bộ sưu tập này
hist-filter-ph = Lọc câu hỏi
hist-all = Xem toàn bộ lịch sử
hist-today-at = Hôm nay, { $time }
hist-sources-n = { $n } nguồn
hist-none = Bộ sưu tập này chưa có câu hỏi nào.

## So sánh (mô tả hành động, FR-CMP)
action-compare-desc = So sánh cạnh nhau các đoạn mà một câu trả lời đã trích dẫn: tóm tắt một dòng, bảng theo khía cạnh và phần văn bản bị tài liệu sau đó loại bỏ. Mỗi ô đều được đối chiếu với đoạn gốc. Cần câu trả lời trích dẫn ít nhất hai đoạn.
cli-compare-superseded = bị thay bởi

## Màn hình so sánh (FR-CMP-01/02)
cmp-back = Quay lại câu trả lời
cmp-title-default = So sánh
cmp-export = Xuất bản so sánh
cmp-copied = Đã sao chép
cmp-loading = Đang so sánh các đoạn được trích dẫn…
cmp-error = Không so sánh được các đoạn này. Hãy thử lại.
cmp-aspect = Khía cạnh
cmp-none = Không đề cập
cmp-superseded = Bị loại bỏ hoặc thay thế bởi [{ $n }]
cmp-dropped = { $n } nhận định không đối chiếu được với đoạn gốc nên đã bị bỏ.

## Hỏi nhanh: cửa sổ nhỏ mở bằng phím tắt toàn cục (FR-SET-03)
qk-window = Hỏi nhanh WiseMann
qk-switch = Bộ sưu tập: { $name }. Đổi bộ sưu tập
qk-close = Đóng (Esc)
qk-hint-open = để mở,
qk-hint-close = để đóng
qk-answer = Câu trả lời
qk-sources = Nguồn
qk-show-all = Xem cả { $n }
qk-empty-title = Hỏi bất cứ điều gì về { $collection }
qk-tip = Hãy hỏi bằng lời của bạn, như khi hỏi đồng nghiệp. Mỗi câu trả lời đều chỉ rõ nguồn.
qk-try = Thử hỏi
qk-retry = Thử lại
qk-reword = Thử từ khác
qk-smaller = Dùng mô hình nhỏ hơn
qk-no-collection = Hãy thêm một bộ sưu tập trong WiseMann trước.
qk-open-main = Mở WiseMann
tray-ask = Đặt câu hỏi
tray-open = Mở WiseMann
tray-quit = Thoát WiseMann

## Cài đặt: hệ thống
set-login = Mở khi đăng nhập
set-login-d = Tiếp tục theo dõi thư mục ở chế độ nền.
set-tray = Hiện trên thanh menu
set-tray-d = Hỏi từ bất kỳ đâu bằng ⌥ Space.

action-data_wipe-desc = Xóa chỉ mục của mọi bộ sưu tập, mọi câu hỏi và câu trả lời đã lưu, cùng các vector tìm kiếm. Tài liệu và mô hình đã tải vẫn được giữ. Chỉ ứng dụng mới làm được việc này.
set-wipe = Xóa toàn bộ chỉ mục và lịch sử
set-wipe-d = Tài liệu và mô hình đã tải vẫn được giữ.
set-wipe-btn = Xóa tất cả
set-wipe-title = Xóa toàn bộ chỉ mục và lịch sử?
set-wipe-body = Chỉ mục của mọi bộ sưu tập và mọi câu hỏi, câu trả lời đã lưu sẽ bị xóa. Tài liệu và mô hình đã tải vẫn được giữ. Không thể hoàn tác.

## Phím tắt (FR-SET-05)
set-sn-shortcuts = Phím tắt
sc-action = Thao tác
sc-keys = Phím tắt
sc-new = Đặt câu hỏi mới
sc-search = Tìm trong lịch sử
sc-switch = Chuyển bộ sưu tập
sc-next-cite = Trích dẫn tiếp theo
sc-open-cite = Mở đoạn được trích dẫn
sc-sidebar = Ẩn/hiện thanh bên
sc-anywhere = Hỏi từ bất kỳ đâu
sc-settings = Cài đặt

## Mở tại đoạn này (FR-ASK-06)
ask-open-at = Mở tại đoạn này

## Xuất câu trả lời (FR-ASK-11)
ask-saved = Đã lưu

## Bộ lọc câu hỏi (FR-ASK-07)
ask-date-week = 7 ngày qua
ask-date-month = 30 ngày qua
ask-date-year = Năm qua
ask-filter-menu = Lọc theo loại tệp
ask-filter-date-menu = Lọc theo thời gian

## Hành động khi lỗi (FR-ASK-10)
error-retry = Thử lại
error-smaller = Dùng mô hình nhỏ hơn
error-go-models = Đến Mô hình AI

## Kéo và thả (FR-COL-02)
drop-hint = Thả để thêm vào { $collection }
drop-hint-sub = Thư mục được thêm cùng mọi thứ bên trong. Tệp của bạn vẫn ở nguyên chỗ cũ.
drop-no-collection = Hãy tạo một bộ sưu tập trước, rồi thả thư mục vào đây.

action-collection_strict-desc = Bật hoặc tắt "chỉ trả lời khi có trích dẫn" cho một bộ sưu tập. Bật: câu nào không đoạn nào hỗ trợ sẽ bị bỏ, và câu trả lời không còn gì là "không tìm thấy". Tắt: câu không có trích dẫn vẫn giữ nhưng được đánh dấu.
ask-strict-off = Trích dẫn nghiêm ngặt: tắt
col-strict = Chỉ trả lời khi có trích dẫn
col-strict-d = Báo không tìm thấy thay vì đoán.
col-rename = Đổi tên…
col-rename-title = Đổi tên bộ sưu tập
col-rename-btn = Đổi tên
col-rename-error = Không đổi được tên. Hãy kiểm tra tên không trống và chưa được dùng.

## Thẻ đang xử lý (thiết kế: Thinking states)
think-warm = Đang khởi động mô hình AI
think-warm-d = Câu hỏi đầu tiên sẽ lâu hơn một chút.
think-search = Đang tìm trong tài liệu của bạn
think-search-d = Đang tìm trong { $n } tài liệu
think-read = Đang đọc { $k } đoạn liên quan
think-read-d = Từ { $n } tài liệu
think-read-sr = Đang đọc các đoạn liên quan
think-writing = Đang viết…
think-slow = Vẫn đang xử lý. Tài liệu dài cần thêm chút thời gian.
think-slow-link = Dùng mô hình nhỏ hơn để trả lời nhanh hơn
think-elapsed = { $s } giây
think-stop-aria = Dừng (Esc)
think-s1 = Tìm
think-s2 = Đọc
think-s3 = Viết

ask-caption = Bộ sưu tập
ask-reword = Thử cách diễn đạt khác

set-about-licences = Giấy phép mã nguồn mở
set-about-feedback = Gửi phản hồi

view-aria = Trình xem tài liệu
view-loading = Đang mở tệp…
view-marked = Đoạn được trích dẫn đã được đánh dấu trên trang này.
view-not-marked = Trang được hiển thị nhưng không thể đánh dấu đoạn trích dẫn.
view-picture = Trang này là hình ảnh nên chưa thể đánh dấu đoạn trích dẫn.
view-page = Trang { $page } / { $pages }
view-prev = Trang trước
view-next = Trang sau
view-zoom-in = Phóng to
view-zoom-out = Thu nhỏ
view-close = Đóng trình xem
view-open-default = Mở bằng ứng dụng mặc định
view-error-missing = Tệp không còn ở vị trí đã lập chỉ mục.
view-error-large = Tệp quá lớn để hiển thị ở đây. Hãy mở bằng ứng dụng mặc định.
view-error = Không thể hiển thị tệp. Hãy mở bằng ứng dụng mặc định.
