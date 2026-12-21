# Hyperliquid Terminal 2.9.29

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.9.29）

- **文字大小**：改做「自動」toggle + 百分比拉桿。自動開跟視窗大小縮放、拉桿灰色唔郁得；關自動用拉桿自訂 80–140%（拖動／滾輪，即時預覽）。
- **時區下拉選單**：時鐘時區改下拉式選單（本地時間／香港 UTC+8／東京 UTC+9／UTC／紐約 UTC-5），撳開 list 選，hover 滾輪照舊。
- **跑馬燈速度拉桿自訂**：唔再用預設掣，純拉桿 10–240 px/s 拖動自訂，滾輪上增下減。
- **設定三掣移到底部**：返回／復原／confirm 由標題下面改到底部固定一排，全部長按先執行，內容喺上面捲。
- **改名**：Mini Mode 改名 **Dock**，Max Mode 改名 **Dashboard**，側欄 toggle、Dock 底部、快捷鍵表、設定說明同步。
- **控件統一**：設定得四種語言——拉桿（文字大小／跑馬燈速度／刷新間隔／折點 60–180／時鐘大小）、下拉選單（時區／數據保留／預設市場／預設 TF）、toggle（自動／開關類）、hold to confirm（返回／復原／confirm／清除數據）。
- **顏色拉桿自訂色**：主題色改色相拉桿（彩虹軌道 0–359°）自訂，即時預覽，取代固定色點；蠟燭/量柱紅綠唔受影響。
- **App 風格視窗**：Dashboard 同 Dock 都用自訂標題列（logo、名 + 模式、拖動移窗、雙擊最大化/還原、最小化/最大化/關閉掣跟 app 配色），唔再用 Windows 原生框。限制：最大化掣冇 Win11 snap layout 彈出、視窗角係直角、縮放用視窗邊緣拖曳。

## 功能

- **Wall 多圖牆**：Top24 排名（24h 交易量），格數 1/4/8/24，折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要。hover 邊格頂部抬頭刷新嗰隻幣。自動滾動 toggle（P 鍵，1/4/8 默認開、24 默認關）。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：全市場約 393 幣，1/2/3/4 filter（HL/Crypto/xyz/自選），搜尋、每欄升降序、星號自選、迷你線 + 窗口%。
- **Single 單圖**：純蠟燭迷你交易所，頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；右鍵選單、自選星號。
- **通用頂部**：一功能一掣（市場/TF/折點/格數），掣面即當前值，撳出 list 選、hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48，hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環、長按 Tab cheatsheet、T TF、G 格數、P 自動滾動、L Wall↔List、方向鍵選格 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定、長按空格 Dock/Dashboard。
- **Dock**：當前螢幕左下角（toggle 同側欄同位），動畫縮放切換，長按空格／長按 toggle 切換（Hold Space to toggle），10 秒輪播 HL Top48（顯示排名）、滾輪換幣，返 Dashboard 喺當前螢幕。
- **設定**：格子樣式鋪滿、全部格 hover 滾輪調整（唔捲成頁）、toggle 擺最右、數值拉桿自訂、下拉選單、底部固定返回／復原／confirm 操作列，全部長按先執行。語言中英、亮/暗/跟系統、主題色、字體大小、右下角時鐘（開關／大小／時區下拉選單，Dock/Dashboard 都顯示），改動即時預覽、長按確認保存。
- **數據**：SQLite 緩存（保留 30/90/180/無限，顯示用量），預載全市場 × 全部 TF、當前頁附近優先、節流避 429；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`），有新版撳下載、再撳重啟自我替換。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
