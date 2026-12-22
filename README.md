# Hyperliquid Terminal 2.9.44

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.9.44）

- **唔要光點**：版本掣 Checking 淨係顯示「Checking…」，冇光點旋轉、冇隨機等待，結果一到即顯示（完成小煙花照舊）。
- **Dock 螢幕同位置自己揀**：設定「系統」讀取而家接住嘅螢幕清單，下拉揀 Dock 擺邊個螢幕，再揀上左／上中／上右／下左／下中／下右六個位置；每次入 Dock 精確落嗰個位，唔再記錄拖移位置（轉換唔再慢慢跑走）。返 Dashboard 就喺 Dock 嗰個螢幕最大化。
- **右鍵選單圖標化**：Wall／List 右鍵第一項「去 Hyperliquid」主題色加右上箭頭，其餘項（開單圖圖表圖標／自選／釘住／複製）每項自繪圖標加文字。
- **填充唔穿模**：色相拉桿彩虹軌道兩端收圓，唔再方角穿出圓角框；左邊 accent bar 收埋入圓角入面。
- 其餘照舊：Dock 版面（頂部資訊一行含窗口%、全闊 16:9 圖表、五格 ticker 扁平橫排單行）、hover Market／TF／Points、hold to change、進度動畫基準加小煙花、卡頓修復、設定 Hermes 置中排版、亮色淺灰、weight 預算 99%、增量攞蠟燭。

## 功能

- **Wall 多圖牆**：Top24 排名（24h 交易量），格數 1/4/8/24，折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要，格底開始／中間／now 三個時間對位。hover 邊格頂部抬頭刷新嗰隻幣。自動滾動 toggle（P 鍵，1/4/8 默認開、24 默認關）。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：全市場約 393 幣，1/2/3/4 filter（HL/Crypto/xyz/自選），搜尋、每欄升降序、星號自選、迷你線 + 窗口%。
- **Single 單圖**：純蠟燭迷你交易所，頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；右鍵選單、自選星號。
- **通用頂部**：一功能一掣（市場/TF/折點/格數），掣面即當前值，撳出 list 選、hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48，hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環、長按 Tab cheatsheet、T TF、G 格數、P 自動滾動、L Wall↔List、方向鍵選格 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定、長按空格 Dock/Dashboard。
- **Dock**：動畫縮放切換，長按空格／長按短 toggle 切換，10 秒輪播所選市場 Top48、滾輪換幣；右上角 hover 出 Market／TF／Points 三掣（平時隱藏）；成窗 660×515（整體 1.28:1）：頂部資訊一行含窗口%（折點×TF）、全闊 16:9 圖表（644×362）、圖下五格 ticker 扁平橫排單行（-1／showing 永遠第二格、左到右發光填滿表示進度、冇底邊進度條／+1／+2／+3，幣名自動縮字唔截斷）、底部 hold toggle + 「長按空格」提示 + 右下時鐘；設定揀邊個螢幕加六個位置（上左／上中／上右／下左／下中／下右），每次入 Dock 精確落位；返 Dashboard 喺 Dock 嗰個螢幕最大化。
- **設定**：四種控件（拉桿／下拉選單／toggle／hold to confirm），設定格唔用滾輪調整（撳／拖／下拉，滾輪捲頁）、toggle 擺最右、底部固定返回／復原／confirm 長按執行。語言中英、亮/暗/跟系統、色相拉桿自訂色、文字大小自動 toggle、右下角時鐘（開關／時區下拉選單，大小跟文字大小），改動即時預覽、長按確認保存。
- **視窗**：app 風格自訂標題列（拖動移窗、雙擊最大化/還原、最小化/最大化/關閉掣跟 app 配色）。限制：最大化掣冇 Win11 snap layout 彈出、視窗角係直角、縮放用視窗邊緣拖曳。
- **數據**：SQLite 緩存（保留 30/90/180/無限，顯示用量），預載全市場 × 全部 TF、當前頁附近優先、增量攞最後幾支、weight 預算用到 99%（1188/分鐘）節流避 429、渲染優先後台靜默補；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`），有新版撳下載、再撳重啟自我替換。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
