# Hyperliquid Terminal 2.10.23

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.10.23）

- **設定即時套用**：改任何設定即刻生效兼保存，冇 OK／Cancel／Apply，離開設定唔再彈窗、冇 scrim 擋。因為即時套用，**Tab 可以入設定**：Tab／Shift+Tab 循環 Wall／List／Single／設定（Ctrl+Esc、F4、側欄、長按 Esc 照舊入設定）。底部三格改做返回／復原（還原入頁前設定）／「已即時套用」狀態。底部快捷鍵欄同長按 Tab cheatsheet 已同步。
- **煙花改拉炮**：完成特效改粗糙反差拉炮——粗紙碎＋紙帶由掣框向外爆，唔再有拖尾貼住掣面；尾段完全消失先完，唔會卡喺按鈕（修復煙花尾卡掣）。
- **1m 異動發光框**：Wall 格同跑馬燈 capsule 嘅 1m 異動改成成個框發光閃爍，唔再流光（光頭繞框行取消）。暗色霓虹光暈、亮色反色啞面框（深色框＋白內框）。
- **亮色 Morandi＋暗色香港霓虹**：亮色低彩度瓷磚風（表面跟選色洗入暖灰），選色係全站主色、白色做輔助面；暗色保留現有階梯推向香港霓虹（深藍黑底、霓虹紅綠、邊框帶選色光）。特效跟模式分叉：拉炮／1m 框／Checking 暗色發光、亮色啞面。
- **數字標明時段**：跑馬燈同 Dock 格嘅升跌標「24h」；懸停卡標「24h」升跌、「24h量排名」同迷你蠟燭「60×TF」，唔使估係 24h 定 5m。
- **滾輪 smooth**：所有 hover 滾輪（頂部掣／側欄切頁／Wall 折點／Single 縮放／Dock 換幣／跑馬燈手捲）改用 smooth delta 分幀步進，唔再一格跳；兩端停照舊。捲動期間即時 display-rate 重繪，唔俾 0.3 秒 gate lump 住。
- **Checking 慢 orb**：檢查過程拉長到隨機 3–5 秒，orb 慢速等速轉、波浪全程平緩，唔再越嚟越躁。

## 功能

- **Wall 多圖牆**：Top24 排名（24h 交易量，固定 24 格，唔顯示格數掣），折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要，格底開始／中間／now 三個時間對位。hover 邊格頂部抬頭刷新嗰隻幣，十字虛線＋時間價 pill 同步去其他圖表。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：頂部左上角多圖牆返回掣；全市場約 393 幣，1/2/3/4 filter（HL/Crypto/xyz/自選），搜尋、每欄升降序、星號自選、迷你線 + 窗口%。
- **Single 單圖**：純蠟燭迷你交易所，頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；Wall 入 Single 蠟燭支數跟 Wall 折點、Single 返 Wall 折點跟蠟燭支數，雙向同一數值；右鍵選單、自選星號，hover pill 時間同步其他圖表；頂部左上角多圖牆圖標＋字掣返 Wall（List 同樣位置，全站返回掣同一圖標同按鈕面）。
- **通用頂部**：一功能一掣（市場/TF/折點），掣面即當前值，撳出 list 選、hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48（capsule 量字反推闊度，價／24h% 永不重疊），hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環（Wall／List／Single／設定）、Ctrl+Esc 入設定、長按 Tab cheatsheet、T TF、L Wall↔List、方向鍵選格 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定（Ctrl+Esc 亦可）、長按空格 Dock/Dashboard。底部一條底欄：左快捷鍵鍵帽、右狀態／時鐘同一行。
- **Dock**：動畫縮放切換，長按空格／長按短 toggle 切換，10 秒輪播所選市場 Top48、滾輪換幣；右上角 Market／TF／Points／Grid 1/4/8／輪播開始停止五掣常駐；成窗 660×515（整體 1.28:1）：頂部資訊一行含窗口%（折點×TF）、全闊圖表拉高填滿（ticker 上下空擋各 2.6px）、圖下五格 ticker 扁平橫排單行（-1／showing 永遠第二格、左到右發光填滿表示進度、冇底邊進度條／+1／+2／+3，幣名自動縮字唔截斷）、底部 mode 格（同 ticker 第一格同闊）+ 「長按空格」提示 + 右下時鐘；設定揀螢幕 1／2／3 加右上／右下位置，物理像素反推 clamp 入 work area，每次入 Dock 驗證落位；返 Dashboard 喺 Dock 嗰個螢幕最大化。
- **設定**：四種控件（拉桿／下拉選單／toggle／hold to confirm），設定格唔用滾輪調整（撳／拖／下拉，滾輪捲頁）、toggle 擺最右、底部返回直接離開、復原還原入頁前設定、第三格顯示已即時套用；Tab/F1–F4 直接切頁離開，唔彈窗。語言中英、亮（Morandi 瓷磚＋白輔助）/暗（香港霓虹）/跟系統、色相拉桿自訂色（選色全站主色）、文字大小自動 toggle、右下角時鐘（開關／時區下拉選單，大小跟文字大小），改動即時套用兼保存。
- **視窗**：app 風格自訂標題列（拖動移窗、雙擊最大化/還原、最小化/最大化/關閉掣跟 app 配色）。限制：最大化掣冇 Win11 snap layout 彈出、視窗角係直角、縮放用視窗邊緣拖曳。
- **數據**：SQLite 緩存（保留 30/90/180/無限，顯示用量），預載全市場 × 全部 TF、當前頁附近優先、增量攞最後幾支、weight 預算用到 99%（1188/分鐘）節流避 429、渲染優先後台靜默補；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`），有新版撳下載、再撳重啟自我替換。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
