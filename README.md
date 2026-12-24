# Hyperliquid Terminal 2.10.20

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.10.20）

- **Smooth 渲染延遲 0.3 秒**：用家動作（撳／鍵／滾輪）即時生效，display-rate smooth 渲染（跑馬燈／設定捲動）等動作後 0.3 秒先開始；窗口內連續動作唔推遲起點，期間保持 33ms 基本節奏唔凍結唔跳格，連續快速動作合併成一次 smooth 階段。
- **全站 UIUX／動畫檢查優化**：切頁淡入（180ms，佈局同點擊即時生效唔等動畫）；Wall 格／跑馬燈 capsule／右鍵選單 hover 表面同框線 140ms 漸變唔再一幀跳色；下拉選單行逐行 stagger 滑入＋統一柔和陰影（頂部選單／設定下拉／彈窗／拖動標籤同一 `anim::soft_shadow`）；toggle 軌道／框／knob 顏色跟 knob 同步滑動；側欄指示條滑動時拉伸、到達收返；載入骨架改 shimmer 光帶掃過（取代原地閃爍）。全部喺 `src/anim.rs` 統一繪製點，框線對齊／圓角 8／唔遮數據照舊。
- **拖動小標籤跟隨數值**：拖緊設定拉桿 knob 上面小標籤跟住行顯示即時數值；Single 平移標籤跟鼠標顯示時間＋收市價，放手即消失。
- **Hold to confirm 蓄力特效**：長按能量前鋒＋火花＋框線充能弧，過 75% 脈動蓄勢，全站 hold 掣共用。

## 功能

- **Wall 多圖牆**：Top24 排名（24h 交易量，固定 24 格，唔顯示格數掣），折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要，格底開始／中間／now 三個時間對位。hover 邊格頂部抬頭刷新嗰隻幣，十字虛線＋時間價 pill 同步去其他圖表。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：頂部左上角多圖牆返回掣；全市場約 393 幣，1/2/3/4 filter（HL/Crypto/xyz/自選），搜尋、每欄升降序、星號自選、迷你線 + 窗口%。
- **Single 單圖**：純蠟燭迷你交易所，頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；Wall 入 Single 蠟燭支數跟 Wall 折點、Single 返 Wall 折點跟蠟燭支數，雙向同一數值；右鍵選單、自選星號，hover pill 時間同步其他圖表；頂部左上角多圖牆圖標＋字掣返 Wall（List 同樣位置，全站返回掣同一圖標同按鈕面）。
- **通用頂部**：一功能一掣（市場/TF/折點），掣面即當前值，撳出 list 選、hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48（capsule 量字反推闊度，價／24h% 永不重疊），hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環、長按 Tab cheatsheet、T TF、L Wall↔List、方向鍵選格 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定、長按空格 Dock/Dashboard。底部一條底欄：左快捷鍵鍵帽、右狀態／時鐘同一行。
- **Dock**：動畫縮放切換，長按空格／長按短 toggle 切換，10 秒輪播所選市場 Top48、滾輪換幣；右上角 Market／TF／Points／Grid 1/4/8／輪播開始停止五掣常駐；成窗 660×515（整體 1.28:1）：頂部資訊一行含窗口%（折點×TF）、全闊圖表拉高填滿（ticker 上下空擋各 2.6px）、圖下五格 ticker 扁平橫排單行（-1／showing 永遠第二格、左到右發光填滿表示進度、冇底邊進度條／+1／+2／+3，幣名自動縮字唔截斷）、底部 mode 格（同 ticker 第一格同闊）+ 「長按空格」提示 + 右下時鐘；設定揀螢幕 1／2／3 加右上／右下位置，物理像素反推 clamp 入 work area，每次入 Dock 驗證落位；返 Dashboard 喺 Dock 嗰個螢幕最大化。
- **設定**：四種控件（拉桿／下拉選單／toggle／hold to confirm），設定格唔用滾輪調整（撳／拖／下拉，滾輪捲頁）、toggle 擺最右、底部固定返回／復原按就彈窗確認、confirm 長按保存；設定頁快捷鍵全停，任何離開嘗試即刻彈窗。語言中英、亮/暗/跟系統、色相拉桿自訂色、文字大小自動 toggle、右下角時鐘（開關／時區下拉選單，大小跟文字大小），改動即時預覽、長按確認保存。
- **視窗**：app 風格自訂標題列（拖動移窗、雙擊最大化/還原、最小化/最大化/關閉掣跟 app 配色）。限制：最大化掣冇 Win11 snap layout 彈出、視窗角係直角、縮放用視窗邊緣拖曳。
- **數據**：SQLite 緩存（保留 30/90/180/無限，顯示用量），預載全市場 × 全部 TF、當前頁附近優先、增量攞最後幾支、weight 預算用到 99%（1188/分鐘）節流避 429、渲染優先後台靜默補；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`），有新版撳下載、再撳重啟自我替換。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
