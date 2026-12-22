# Hyperliquid Terminal 2.10.1

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.10.1）

- **DB 預載唔再似卡住**：冷啟動全市場 393 幣 × 8 TF = 3,144 個請求、約 102,180 weight，99% 預算（17.8/秒）下最快約 96 分鐘清完，側欄而家顯示埋預計分鐘。修五處：畫面請求透支有底（-240，唔再無限欠落去餓死預載）、貴請求（1h 92 weight）唔再擋住後面平請求、1m/3m 預載新鮮窗最少 10 分鐘唔再翻炒排隊、年輕幣（歷史唔夠 90% 窗口）全量攞過一次 24 小時內唔再重攞、覆蓋檢查埋連續性（中間有窿會全窗補返，太舊超出窗口嘅窿唔追）。另：LIVE 由右上角搬去底部狀態列（frame ms · wgpu 旁邊），全屏唔再疊字；入咗 Settings 一律長按返回先離開，Tab／F 鍵／Esc／側欄掣封起；Settings 長按 Tab／側欄滾輪想離開出返回彈窗，左右鍵選擇、Enter 確認、默認左邊返回；Dock 右上角 Market／TF／Points 常駐顯示唔再隱藏；工作列 icon 唔再變 egui 預設 e 字（視窗 icon 同 exe icon 統一 A 版）。


## 功能

- **Wall 多圖牆**：Top24 排名（24h 交易量），格數 1/4/8/24，折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要，格底開始／中間／now 三個時間對位。hover 邊格頂部抬頭刷新嗰隻幣。自動滾動 toggle（P 鍵，1/4/8 默認開、24 默認關）。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：全市場約 393 幣，1/2/3/4 filter（HL/Crypto/xyz/自選），搜尋、每欄升降序、星號自選、迷你線 + 窗口%。
- **Single 單圖**：純蠟燭迷你交易所，頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；右鍵選單、自選星號。
- **通用頂部**：一功能一掣（市場/TF/折點/格數），掣面即當前值，撳出 list 選、hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48，hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環、長按 Tab cheatsheet、T TF、G 格數、P 自動滾動、L Wall↔List、方向鍵選格 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定、長按空格 Dock/Dashboard。
- **Dock**：動畫縮放切換，長按空格／長按短 toggle 切換，10 秒輪播所選市場 Top48、滾輪換幣；右上角 hover 出 Market／TF／Points 三掣（平時隱藏）；成窗 660×515（整體 1.28:1）：頂部資訊一行含窗口%（折點×TF）、全闊 16:9 圖表（644×362）、圖下五格 ticker 扁平橫排單行（-1／showing 永遠第二格、左到右發光填滿表示進度、冇底邊進度條／+1／+2／+3，幣名自動縮字唔截斷）、底部 hold toggle + 「長按空格」提示 + 右下時鐘；設定揀邊個螢幕加四角位置（上左／上右／下左／下右），每次入 Dock 精確落位；返 Dashboard 喺 Dock 嗰個螢幕最大化。
- **設定**：四種控件（拉桿／下拉選單／toggle／hold to confirm），設定格唔用滾輪調整（撳／拖／下拉，滾輪捲頁）、toggle 擺最右、底部固定返回／復原／confirm 長按執行。語言中英、亮/暗/跟系統、色相拉桿自訂色、文字大小自動 toggle、右下角時鐘（開關／時區下拉選單，大小跟文字大小），改動即時預覽、長按確認保存。
- **視窗**：app 風格自訂標題列（拖動移窗、雙擊最大化/還原、最小化/最大化/關閉掣跟 app 配色）。限制：最大化掣冇 Win11 snap layout 彈出、視窗角係直角、縮放用視窗邊緣拖曳。
- **數據**：SQLite 緩存（保留 30/90/180/無限，顯示用量），預載全市場 × 全部 TF、當前頁附近優先、增量攞最後幾支、weight 預算用到 99%（1188/分鐘）節流避 429、渲染優先後台靜默補；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`），有新版撳下載、再撳重啟自我替換。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
