# Hyperliquid Terminal 2.9.21 — Hyperliquid 多圖牆（Rust 版）

正式計劃名 **Hyperliquid Terminal**（2.5 前叫 HLWall）。

Windows 11 單一 exe，唔使安裝任何 runtime。雙擊 `HyperliquidTerminal.exe` 就開。
未簽名，SmartScreen 彈「Windows 已保護您的電腦」時撳「其他資訊 → 仍要執行」。

## 2.9.21

- 折點快捷鍵 `+`／`-`：每次 ±10 點（同 Wall 滾輪一格同長度），clamp 60–180，底部提示同 cheatsheet 同步。

## 2.9.20

- 左上角幣名掣顯示排名 #1 #2，滾輪喺成交量 Top48 入面循環轉幣（到尾返頭）。

## 功能

- **2.9.19 按版本號更新 + 迷你 toggle 右邊 + DB 無限保留**：側欄底部版本號變更新掣（Tailscale 式）——開 app 自動檢查 GitHub repo `Kailamgor/Hyperliquid-Terminal` 最新 Release，撳版本號亦可手動檢查；有新版掣面顯示「⬆ 更新至 vX.Y.Z」，撳落下載，顯示進度，下載完撳「↻ 重啟更新」自我替換重啟（Windows 唔俾覆寫運行中 exe，做法係將舊 exe rename 做 `.old.exe`、新 exe 搬入原位再啟動，舊檔下次開 app 自動清）。**Release 要求**：tag 用 `vX.Y.Z`，資產同時附 Win11 zip 同裸 `HyperliquidTerminal.exe`（自我替換食裸 exe；得 zip 嗰陣下載 zip 去 exe 旁邊俾用戶手動解壓）。Repo／Release 要公開，私有 repo 未授權 API 會回 404，掣面會顯示檢查失敗。Exe 未簽名，新版一樣可能彈 SmartScreen。迷你窗 toggle 搬去右邊，連「Mini mode:／迷你模式:」標籤，底部提示改「Space to toggle／空格切換」。設定數據保留加「無限」選項（永不 prune），設定頁顯示 DB 用量（已存蠟燭行數加檔案大小，包 WAL）。
- **2.9.18 迷你 toggle 修復 + P 掣滾輪**：側欄迷你 toggle 文字唔再俾 pill 遮住（量度字寬，太長自動縮短做「Mini · Space」，全文留 tooltip）；迷你窗左上角保留同一粒 toggle，mouse 撳即退出迷你返最大化（拖窗唔受影響，空格／M 照舊），幣名置中避開 toggle 唔重疊；自動滾動 P 掣 hover 加滾輪：滾輪上開、下關（窄窗圖標掣同寬版掣一樣），撳掣同 P 鍵照舊。
- **2.9.17 設定 hover 唔捲成頁 + Hold to confirm**：設定頁鼠標擺喺格上面滾輪只調整嗰格，整體菜單唔捲動（hover 格嗰陣停用成頁捲動，離開格先捲頁）。設定改動先暫存做草稿，右上角固定「長按確認／Hold to confirm」掣長按 0.8 秒先套用同儲存，普通撳唔生效；離開設定頁未確認嘅改動棄掉。數值格自定 block 同固定參數 block 之間加間隔分開。設定 toggle 擺最右正常大細，唔鋪滿成行。設定抬頭凍結：標題同 Hold to confirm 掣固定頂部，捲動時唔跟捲。所有滾輪有盡頭：側欄切頁、幣排名轉幣、市場／TF／格數／排序／設定格全部兩端停唔循環（Tab 切頁同迷你自動輪播照舊循環）。迷你窗加「空格返回最大化」提示。側欄迷你掣搬去左下角語言掣上面，圓角格鋪滿闊度同語言／主題菜單同一風格，toggle 開關樣式，空格開關同步狀態。
- **2.9.16 Wall hover 刷新抬頭**：多圖牆鼠標擺邊格，頂部抬頭即刻刷新做嗰隻幣數據（幣名／價／24h%／24h 高低／交易量／窗口%／資金費率／未平倉），鍵盤方向鍵游標選格同步刷新；移開牆保留最後一隻。頂部幣名掣 hover 滾輪轉上一個／下一個幣（跟排名），頂部數據同步刷新，Wall 游標跟住。設定頁所有按鈕組橫向鋪滿控制欄（主題圖標、色點均分、開關同動作掣鋪滿）；跑馬燈速度同刷新間隔用預設按鈕加自定值，hover 上去滾輪調整。設定全部格子 hover 滾輪調整（語言／主題／主題色／字體／市場／TF／折點／開關／數值；數值轉格子樣式同其他設定格一致），hover 格先調值唔捲頁，離開格先捲頁；外觀保留原有格子樣式。
- **2.9.15 迷你模式輪播**：迷你模式每 10 秒自動輪播換幣（自選優先，冇自選跟多圖牆排名），頂部有倒數條；滾輪手動換幣（上一個／下一個）並重置計時。復原掣同 ‹ › 方向掣移除，空格／M 還原照舊，成個迷你窗可拖動。
- **2.9.14 空格固定主螢幕最大化 + 迷你固定主螢幕右上角**：空格（同 M／迷你掣）由迷你還原一律去主螢幕最大化，唔跟迷你拖去邊個螢幕；入迷你一律固定主螢幕右上角（工作區右上、避工作列、留 12pt 邊），舊記住嘅迷你位置唔再用。實作：egui 只俾當前螢幕大小冇主螢幕原點，所以 Windows 用 Win32 SPI_GETWORKAREA 攞主螢幕工作區，先搬入主螢幕再最大化。

- **2.9.13 設定頁取消欄數預設 + 格數數字 + 迷你獨立掣**：格數掣直接顯示數字 1／4／8／24（唔再寫 2×2／2×4），tooltip 同步；迷你模式做側欄獨立按鈕，同 Wall/List/Single 分開一組、唔入 Tab 頁面循環，撳即入迷你，空格照舊。側欄上面滾輪切頁 Wall→List→Single→Settings 循環（跟拖曳次序，迷你唔入，同 Tab 同一邏輯）。TF 滾動唔循環：滾輪／撳／T 鍵到 1m 同 1d 兩端停，唔返轉頭。Wall 頁加自動滾動 toggle：隨時間 10 秒自動下一頁，默認格數 1/4/8 啟動、24 唔啟動，手動 toggle 後跟用戶選擇存 DB，P 鍵同步。側欄移除拖曳點點同重排，次序固定 Wall/List/Single/Mini/Settings。設定頁取消欄數預設：設定頁保留，只移除「牆欄數」（自動/4/6）選項，欄數永遠自動跟視窗闊度（闊 6 窄 4）；舊 DB 存落嘅欄數值忽略。

- **2.9.11 按鈕框線對齊**：全部按鈕框線像素對齊、圓角統一半徑 8；移除 egui hover 預設擴大（hover 掣唔再大過鄰掣），hover 框同掣 rect 完全重合唔再大一圈細一圈，焦點框／牆游標／拖曳框外邊同目標 rect 一致。
- **2.9.10 List 欄位全升降序**：List／選幣列表欄位標題（名次、幣、現價、24h 升跌、24h 交易量、資金費率）全部可撳切換升序／降序，再撳同一欄反轉方向，箭嘴 ▲▼ 顯示當前方向；左上排序掣同步顯示欄位加方向箭嘴，撳／滾輪循環全部升降模式。舊設定排序值照舊兼容。
- **2.9.9 光暗按鈕橫向鋪滿**：側欄底部太陽／月亮／電腦三粒主題掣橫向鋪滿成行闊度，同上面中文／EN 掣左右對齊，唔再細粒縮喺中間。
- **2.9.8 通用頂部一功能一掣 + 底部唔撞 UI**：頂部跟 Wall 抬頭格式統一，Wall/List/Single 三頁一樣——每個功能只顯示一粒掣，掣面即當前顯示（市場 1 HL／TF 15m／折點 60／格數 24，Single 換蠟燭支數＋暫停），撳落循環下一個、hover 滾輪轉動切換，唔再成排掣；hover 框用掣本身 rect 對位，滾輪喺掣上面即刻生效。List 排序 filter 一粒掣擺最左，移除重複市場 tab 排（市場用頂部掣）。1/2/3/4、T、G 鍵照舊。Wall 底部註腳固定預留高度喺牆格下面，文字簡化加截斷，唔再同最後一行格重疊；狀態列高度修好。頂部底部 padding 加大，框線唔壓下面內容。全 app 圓角統一半徑 8（格／掣／卡片／面板／輸入框；toggle pill 同幼條除外）。
- **2.9.7 Wall 滾輪反轉 + 載入優先 + 圓角語言統一**：Wall mode 滾輪方向反轉、每格 10 點（向上 −10、向下 +10，clamp 60–180），工具列折點區 hover 滾輪同步；Single 滾輪唔變。載入緊嘅當前畫面格排隊伍最前（單圖焦點＞可見牆頁＞牆池＞其他），併發 8 降到 3、請求間隔 120ms 節流、預載只喺完全閒置先行（400ms 間隔）唔搶當前畫面；429 長退避（2s→4s）加全域冷卻 5→10→20→30 秒，冷卻期間唔派請求，失敗請求返隊頭冷卻後優先重拉。設定主題色票右邊唔再俾遮，選中圈完整。框線統一圓角 8 灰框（面板/卡片/彈出/提示框/選單），語言統一（中文全中文、英文全英文，幣名/TF/CSV 等專名除外）。底部提示同 cheatsheet 同步。**1/2/3/4 分頁行為**：Wall 頁直接切 Wall 市場／自選池唔開菜單（頂部掣同鍵一樣）；List 頁轉 List 清單，頂部嗰組 1/2/3/4 喺 List 頁收起，只留 List tab 一組；Single 頁照舊開選幣列表。
- **2.9.6 Tab 切頁 + 1234 滾輪 + 設定自適應**：頂部 1/2/3/4 每粒 hover 滾輪切去嗰個市場／開嗰個列表，選中底線四粒一致（同一時間得一粒）；List 頁入面鍵盤 1/2/3/4 切 List 自己嘅市場清單唔開彈出列表，List tab 同排序 filter hover 滾輪切換（頂部掣照舊開選幣列表，唔打架）。DB 預載覆蓋全市場所有幣×全部 TF，當前頁附近 300 個排最前優先拉，其餘後台慢慢補守 rate limit，側欄真百分比。設定頁徹底自適應：控制項闊度跟可用闊度同 clip 計、預留 scrollbar 加安全邊距、stepper／確認掣／DB 路徑唔再固定像素推爆，唔同 DPI／字體大小唔穿邊。Tab 直接切側欄頁面：短按 `Tab` 即刻循環切頁 Wall → List → Single → 設定 → Wall（跟側欄拖曳次序，迷你係視窗狀態唔入循環，設定永遠最後），`Shift+Tab` 反向；唔使再入側欄焦點上下揀加 Enter，側欄焦點模式退出用戶流程。長按 `Tab` cheatsheet 照舊。底部提示欄同 cheatsheet 同步。
- **2.9.5 啟動修復**：exe 靜默唔啟動修復——啟動 log 寫入 exe 旁邊 `hyperliquid-terminal.log`（panic／DB／renderer 失敗全部記錄）；DB 開唔到自動 fallback 臨時 DB 唔再靜默死；wgpu 初始化失敗自動重試 glow renderer。build.bat 重寫：CRLF 換行＋純 ASCII（舊版 LF＋UTF-8 中文令 cmd 解析爛晒逐段報錯），錯誤訊息清楚 pause 唔閃退。
- **2.9.4 DB 預載條 + hover 滾輪 + 迷你還原當前任務**：載入條移去**側欄左下角**，顯示 DB 預測預載真實進度（done/total，排隊中唔會假 100%）；後台預估用戶動作提前下載存 DB——焦點幣鄰近 ±2 隻、相鄰 TF、Wall 下一頁、List 游標以下行、自選清單，守 rate limit 一次一隻慢慢載，DB 已有新鮮數據就跳過。底部提示同狀態文字簡化，浮動進度框移除唔再遮圖表文字。**hover 工具列分區普通滾輪都控制嗰區**（唔止側滾輪）：市場/TF/格數向下＝下一個、向上＝上一個；折點區同 Wall 滾輪一致（2.9.7 起上 −10 下 +10）；跑馬燈 hover 滾輪捲動。**空格退出迷你還原最大化兼返當前任務**：入迷你前模式/幣/TF/格數頁/游標全部保留，迷你換幣唔郁主任務。

- **2.9.3 Tab 撞鍵修復 + 長按 Esc + 迷你修復**：`Tab` 只轉側欄（短按入側欄、再撳返主內容，`Shift+Tab` 同樣，移除五區迴圈）；封死 egui 原生 Tab／方向鍵切 widget 選項（設定頁選項唔再俾 Tab 郁，搜尋框打字例外）。側欄焦點隔離：只認 `↑↓` 揀項、`Enter` 啟動、`Tab`／`Esc` 返主內容、長按 `Tab` cheatsheet，其他全域鍵（左右、1-4、打字搜尋、功能鍵、空格、F1-F4）唔漏去底層；底部提示欄顯示側欄鍵位。**長按 `Esc`（≥0.4 秒）入設定頁**，短按逐層退、`Esc Esc` 返 Wall 照舊，長按鬆手唔再退一層。迷你模式圖表填滿視窗高度唔再下半空白，頂部資訊唔裁切，拖標題／空白／圖表區移動視窗（掣位唔觸發拖曳），還原返原尺寸位置、迷你位置記住。Single 自動切幣／切 TF／入出保留用戶蠟燭根數（存 DB），手動滾輪先改。市場／TF／格數掣選中底線改像素對齊幼線，冇光暈糊邊。Single 滑鼠側鍵前進／後退切幣。List 同搜尋顯示全 HL 市場（約 393 隻，虛擬捲動，迷你線按可見行後台慢慢載、佇列上限守 rate limit、429 退避），開 app 左下角載入進度條載完消失。框線統一灰色幼框，主題色只留焦點游標／選中底線；搜尋面板撳外面自動消失兼唔誤觸底層。空格退出迷你還原最大化（入迷你前最大化先恢復）。設定頁唔再穿出右邊，toggle knob 正圓兼五粒獨立動畫。主動獵蟲修：單圖價格軸標籤裁切、側欄焦點牌壓 logo。

- **2.9.2 快捷鍵定版**：Wall `↑↓←→` 揀格（游標框常駐、跨頁跟住）、`Enter` 入該格單圖；`T` TF 循環（`Shift+T` 反向，工具列 TF 掣同側滾輪照舊）、`G` 格數循環 24→1→2×2→2×4（`Shift+G` 反向），方向鍵唔再切 TF、折點改滾輪／工具列 ▲▼／側滾輪。底部加快捷鍵提示欄按模式顯示（設定可閂）。功能優先連打搜尋：單打 `L/M/P/T/G` 執行功能（280ms 短窗），窗內連續打第二個字母就取消功能、開全市場搜尋入晒兩個字（例如 `L` 後即打 `T` 搜尋 LT；非功能字母即刻開搜尋，`B` 後打 `T` 一樣係 BT）。**移除 `?` 快捷鍵面板同側欄快捷鍵入口**，保留長按 `Tab` cheatsheet（內容跟新鍵表）。

- **2.9.1**：長按 `Tab`（≥0.4 秒）撳住顯示快捷鍵 cheatsheet、鬆開消失；短按 `Tab` 跳去側欄焦點（↑↓ 揀、Enter 啟動），再撳 `Tab` 或 `Esc` 返主內容；`Shift+Tab` 保留五區迴圈反向行。側欄可拖曳重排（Wall/List/Single/迷你，grip 拖動存 DB；快捷鍵入口 2.9.2 移除），**設定固定側欄底部**（語言/主題之上）唔參與拖曳；`F1`–`F4` 跟模式唔跟位置。主題圖標掣縮細緊湊（側欄三粒細掣置中、設定頁 segmented 收窄）。頂部市場/TF/格數掣移除填滿高亮，選中只係主題色字加幼底線，hover 先有反應。**價格警報移除**（側欄入口、右鍵項、面板、toast 全刪，DB 舊數據留低唔讀）。`4` 開自選列表（頂部「4 自選」掣並排，同 1/2/3 同一套 ↑↓/Enter/Esc/搜尋）。`Space` 切換迷你/完整模式（`M` 後備保留），暫停輪播改 `P`。Wall 鍵位（2.9.2 定版取代）：`1` HL Top48／`2` Crypto Top48／`3` xyz Top48 開選幣列表、`4` 自選、方向鍵揀格、Enter 入單圖、T TF、G 格數。

- **2.9 RPG 焦點迴圈 + 快捷鍵整理 + 面板互斥**：`Tab` 循環焦點區（側欄→市場→TF→折點/格數→主內容→返側欄，`Shift+Tab` 反向），呼吸光框加區名牌，方向鍵區內移動、Enter 確認、Esc 退一層（面板→選幣列表→焦點→返 Wall）；未撳 Tab 前所有舊鍵位原封不動。Enter 裁決：焦點喺牆格＝入單圖，焦點喺折點/格數區或者無焦點＝切格數。快捷鍵面板分組鍵帽排版（模式/焦點迴圈/選幣/圖表/視窗）。面板同一時間只開一個（警報/快捷鍵/警報表/選幣列表互斥），Esc 閂、撳外閂、唔出界；側欄 active 底色只認模式頁，唔再三項齊亮。迷你模式 ‹ › 掣固定位、幣名置中截斷；頂部價錢/24h% 固定欄寬唔跳位。單圖滾輪跟圖表慣例：向上放大（支數減少）、向下縮小（支數增加）；Wall 折點滾輪維持向上 +1。
- **2.8.1 修縮小視窗佈局**：主視窗最小尺寸 980×640（迷你模式例外 380×240），唔俾拉細過下限；List/選幣列表改固定像素欄位、數字右對齊，窄嗰陣自動收起來源/資金費率/量欄，窗口% 同價錢唔再重疊；頂部統計按闊度收起次要項，工具列 hover 分區框淡化，選幣列表夾入視窗內。
- **2.8 新增（模式命名 + 全市場搜尋 + 自選/排序 + 終端補完）**：
  - **三模式**：側欄 **Wall mode（多圖牆）／List mode（列表）／
    Single mode（單圖）**／設定，`F1`–`F4` 跟次序，`L` 鍵 Wall↔List
    切換。List mode 取代舊 Top 48 入口：三市場 Top48 tab + **自選 tab**，
    每行星號/名次/幣/迷你折線+窗口%/價/24h%/24h 量/資金費率/來源，
    撳行入單圖 K 線。
  - **全市場搜尋**：選幣列表同 List mode 搜尋框打字即搜**全部幣**
    （Crypto + xyz 兩 dex 共約 390 隻，唔止 Top48），跨市場結果標明
    來源、xyz 保留 `xyz:` 前綴，相關度（完全一致 > 前綴 > 包含）加
    24h 量排序，顯示頭 50 個加總數（例如 50 / 123）。冇打字照舊
    顯示當前市場 Top48。數據共用同一對 meta 請求，唔加請求。
    48 名以外嘅幣揀咗會釘住，排名刷新唔跳走。
  - **自選清單**：列表/選幣星號、牆格右鍵、單圖頂部星號加入/移除；
    List mode 自選 tab 顯示，存 DB 重開保留；自選序模式下 ↑/↓ 調序，
    空清單有提示。
  - **排序切換**：List/選幣/自選可按 24h 量、24h% 升、24h% 跌、價格、
    幣名、資金費率排序（欄頭撳或者排序掣，箭嘴標方向），存設定；
    牆排名照舊按量。
  - **資金費率 / 未平倉量**：頂部資訊欄顯示當前幣資金費率（% 加下次
    每小時結算倒數）同 OI（美元值加幣量），xyz 股票永續一樣；
    List mode 有資金費率欄加排序。數據嚟自 metaAndAssetCtxs，唔加請求。
  - **快捷鍵說明**：長按 `Tab` 顯示 cheatsheet、鬆開消失（2.9.2 移除 `?` 面板同側欄入口）；底部提示欄按模式顯示相關鍵。
  - **迷你模式**：`M` 鍵或者側欄掣縮成置頂小窗（380×240），顯示一隻
    幣價/24h%/資金費率/OI/迷你圖，‹ › 換幣（自選優先），拖窗移動，
    撳還原返原本大小位置。
  - **版面記憶**：視窗大小位置、當前模式、市場、TF、自選 tab 重開
    還原（存 DB，位置夾返可見範圍）。
  - **右鍵選單 + 價格警報**：牆格/List 行右鍵——去單圖、釘住、加入/
    移除自選、設定價格警報、開 Hyperliquid 網頁
    （`app.hyperliquid.xyz/trade/<coin>`）、複製幣名。警報目標價
    上穿/下穿觸發彈 toast 加聲，觸發後自動移除；側欄 🔔 睇警報
    列表可刪，存 DB。
  - **斷線重連狀態**：狀態列顯示數據舊咗幾多秒、重連次數、下次重試
    倒數（指數退避 10–60 秒），恢復時狀態列提示，唔彈窗騷擾。

- **2.6 新增（頂部同單圖大改）**：
  - **交易所式頂部 header**：資訊擺返頂部——左邊當前幣選擇器
    （幣名＋市場＋▾，撳開選幣列表）、大字價錢、24h%、24h 高/低、
    24h 量、窗口%（支數×TF）、資金費率、LIVE/STALE、更新時間；
    第二行市場掣、TF（‹ ›）、折點/格數（牆）或者顯示支數/繼續暫停
    （K 線頁）。跑馬燈照舊喺最頂一條。
  - **1/2/3 打開列表選幣**：撳 `1` 開 HL、`2` 開 Crypto、`3` 開 xyz
    市場嘅 Top 48 列表（交易所風格下拉：搜尋、名次/幣/價/24h%/
    24h 量/來源），頂部市場掣撳落去一樣開對應列表。**三個市場各自
    Top 48 齊全**，同牆排名/跑馬燈共用同一對 meta 請求，唔重拉。
    撳一隻即刻入 K 線頁，牆 scope 跟住所揀市場走。列表鍵盤：
    `↑`/`↓` 上下移動高亮（到頭尾停，列表跟住捲，搜尋打字時照樣得）、
    `Enter` 確認入 K 線、`Esc` 閂列表返原頁、`1`/`2`/`3` 切換列表市場
    （搜尋框有字嗰陣數字打入搜尋）；列表開住期間 ↑/↓ 唔跳折點檔、
    Enter 唔切格數。滑鼠撳照舊。
  - **側欄次序**：多圖牆（第一）→ Top 48 選幣（第二）→ K 線（第三，
    迷你交易所睇 K 線）→ 設定（第四）；`F1`/`F2`/`F3`/`F4` 跟新次序。
    Top 48 頁有 HL/Crypto/xyz 三個 tab，各自 48 名。
  - **單圖純蠟燭**：移除折線模式同蠟燭/折線切換，K 線頁永遠蠟燭
    加紅綠量柱；移除「上一隻/下一隻」掣，繼續/暫停保留（喺頂部）。
    **滾輪滾圖表大小**：K 線頁滾輪一格 ±1 支改顯示蠟燭支數
    （60–180，預設 100，取代 2.5 嘅滾輪不滾動），頂部 −/支數/＋/重置
    同 ↑/↓ 跳檔（60/90/180）同步，窗口% 跟顯示支數；舊縮放滑桿移除，
    拖曳平移、雙擊重置（返 100 支）照舊。
  - **用詞**：主題「光色」改「亮色」（太陽圖標加亮色，英文 Light 不變）。
  - **視窗縮細自動格數**：Wall 跟視窗大小自動切 24 → 8（2×4）→
    4（2×2）→ 1 格，拉大自動切返多格，斷點有 40px 遲滯唔來回跳。
    手動切格數（2.9.2 起用 G）：手動揀咗之後跟手動，視窗縮到唔夠位先
    自動降格（頂部格數掣顯示「·自動」），拉返大恢復手動揀嗰個。
    格內文字跟格大小縮放（窄格縮字、收起次要標籤），唔再疊字。
  - **窄視窗頂部三框**：頂部欄收縮成三個框排滿寬度——框一幣/市場
    選擇器（連價同 24h%）、框二 TF 選擇器「‹ 15m ›」箭嘴切換、
    框三折點/格數（K 線頁係顯示支數/暫停）；闊視窗維持完整 header。
  - **側滾輪跑馬燈**：滑鼠喺跑馬燈上面，橫向 tilt wheel 左右手動
    滾 ticker（Shift+滾輪做後備），hover 期間自動滾動暫停、鬆開恢復；
    橫向事件只俾跑馬燈，垂直滾輪照舊切折點/支數，唔打架。
  - **頂部欄側滾輪分區控制**：滑鼠擺上邊區先控制邊區，hover 嗰區
    有 accent 框高亮——市場區側滾切市場、TF 區側滾切 TF、折點區
    側滾切折點數（K 線頁係顯示支數）、格數區側滾切格數模式；
    窄視窗三框一樣分區。橫向只喺 hover 頂部欄/跑馬燈時生效。
  - **主題圖標唔要字**：太陽/月亮/電腦淨圖標放大，移除下面
    亮色/暗色/跟系統文字（側欄同設定頁都係），hover tooltip 保留說明。

- **2.5 新增**：
  - **改名**：正式名 Hyperliquid Terminal，視窗/側欄/設定頁標題、
    zip（`HyperliquidTerminal-Rust-2.5.0-Win11.zip`，2.6 係 `HyperliquidTerminal-Rust-2.6.0-Win11.zip`）同 exe
    （`HyperliquidTerminal.exe`）全部跟新名。DB 改名做
    `hyperliquid-terminal.db`，舊 `hlwall.db` 放喺 exe 同目錄會
    自動遷移改名（連 WAL），緩存同設定唔會唔見；舊 HLWall zip 保留。
  - **滾輪微調折點**：多圖牆頁滑鼠滾輪一格 **10 點**（2.9.7 反轉：向上 −10、向下 +10，
    clamp 60–180），工具列顯示實際點數（例如 73），窗口標籤跟實際
    點數（73×15m）。↑/↓ 鍵同工具列 ▲▼ 維持跳檔 60/90/180，
    設定頁三檔係快速預設。滾動停低先攞數據（debounce），唔會逐格打 API。
  - **獨立圖滾輪不滾動**：Single Chart 頁滾輪完全唔郁——唔縮放、
    唔切點數、唔捲頁。縮放用常駐 −/滑桿/＋/重置掣，拖曳平移照舊。
  - **Top 48 選幣**：側欄「Top 48 選幣」（或者 F4）開三市場綜合頭
    48 名列表（名次、幣、價、24h%、24h 量、來源），可搜尋幣名，
    撳一隻直接入獨立圖 K 線（蠟燭模式按需攞 300 支）。揀咗頭 24
    以外嘅幣會釘住顯示，排名刷新唔會跳走，Dock Loop 自動暫停。
    跑馬燈撳一項一樣入 K 線。
  - **主題圖標**：亮色/暗色/跟系統改太陽/月亮/電腦圖標加細字，
    側欄底部同設定頁都係（圖標自己畫，唔靠字體 glyph）。
  - **主題色**：設定頁外觀組揀界面強調色，預設而家嘅綠，另有藍、
    紫、橙、粉紅、青、金黃，色票圓點揀、active 有圈。套用到側欄
    active、segmented 高亮、掣、跑馬燈 hover、進度條；
    蠟燭/量柱/24h% 紅綠唔受影響。存 DB 即改即生效。

- **2.4.1 載入性能**：排名同跑馬燈共用同一對 dex 請求（並行，唔再
  各自拉一次 = 由 4 個 meta 請求減到 2 個）；牆蠟燭 8 並發（舊 3）；
  可見頁格優先載入；DB 緩存新鮮就唔重拉；180 日 backfill 等首屏齊
  先開始兼跳過已緩存嘅 series；蠟燭寫入 DB 行背景 thread 唔阻 UI；
  啟動批量讀緩存（一次 query 讀晒 24 隻）；prune 行背景。狀態列固定
  高度、長訊息省略號截斷，唔再同幀時間疊字。

- **頂部跑馬燈（2.4 新增）**：畫面最頂全寬滾動帶，3 個市場綜合
  （HL = Crypto + xyz 合併去重），按 24h 交易量攞頭 **48 隻**
  （多過牆嘅 24 格），每項幣名、價錢、24h 升跌% 紅綠，
  來源用色點標明（青 = Crypto、橙 = xyz，xyz 幣名保留 `xyz:` 前綴）。
  平滑滾動、hover 暫停、撳一項跳去嗰隻幣嘅獨立圖
  （唔喺當前 Top 24 會先切去 HL 池再定位）。設定頁可開關同調速度。
- **格數模式（2.4 新增，2.9.2 改 G）**：`G` 或者工具列格數掣循環
  **24 格（6×4 全牆）→ 1 格 → 2×2（4 格）→ 2 行×4 列（8 格）→ 24**。
  細過 24 嘅模式每 10 秒自動下一頁（1 格下一隻、2×2 下 4 隻、
  2×4 下 8 隻，頁與頁唔重疊，loop 返頭），底部顯示頁碼同
  10 秒倒數條，`P` 暫停（2.9.1 起）。格大字體跟住放大。模式存 DB。
- **左右 TF / 上下折點（2.4 新增）**：Wall 頁 `←`/`→` 循環切換
  timeframe（1d↔1m 循環），工具列 TF 兩邊有 `‹` `›` 掣；
  `↑`/`↓` 循環折點 60→90→180，工具列有 `▲ 60 ▼` 掣。
  K 線頁 `←`/`→` 一樣循環切 TF（2.6 移除上一隻/下一隻）。

- **Wall View 多圖牆**：固定 Top 24（排名跟滾動 24h 交易量），6×4 一屏睇晒
  （窄自動 4×6，欄數可設定自動/4/6，兩者都啱啱排滿 24 格冇空格尾）。
  每格：名次、幣名、現價、窗口 %、24h % 細字、折線、
  底部紅綠 Volume bars（跟每支蠟燭升跌：升綠跌紅，色相同蠟燭，透明度跟量大小）、
  24h 交易量。
- **窗口 % 定義（重要）**：主百分比係**成段圖表窗口**嘅升跌——畫出嚟嗰
  60／90／180 支蠟燭第一支開市價到最後一支收市價，標籤寫「60×15m -0.88%」
  （點數×TF）。**唔係**過去 15 分鐘嘅升跌。24h 升跌另外細字標明。
- **折線點數 60–180 任意值**（預設 60）：牆頁滾輪一格 ±1 微調，
  設定頁 60／90／180 分段掣係快速預設，↑/↓ 同 ▲▼ 跳檔。
  舊三檔值同舊滑桿值照讀。
  K 線頁另攞 300 支長窗口，預設顯示最近 100 支（60–180 滾輪調）。
- **K 線頁（單圖，迷你交易所）**：撳格/選幣入，純蠟燭加紅綠
  Volume pane；crosshair 顯示 OHLCV；蠟燭升綠跌紅（燭身燭芯同色，
  forming candle 同色半透明，hover 只加外框唔改色），量柱跟蠟燭紅綠；
  滾輪改顯示支數 60–180（±1 一格），頂部 −/支數/＋/重置、↑/↓ 跳檔，
  拖曳平移、雙擊重置返 100 支；窗口 % 跟實際顯示支數。
  Dock Loop 每 10 秒輪播，繼續/暫停喺頂部（冇上一隻/下一隻）。
  幣資訊（價/24h%/高低/量/窗口%/資金費率）全部喺頂部 header，
  圖下面六個統計。
- **市場**：HL（Crypto + xyz 合併重排）/ Crypto / xyz，預設 HL。
  TF：1m/3m/5m/15m/30m/1h/4h/1d，預設 15m。
- **SQL 長期緩存（2.4）**：SQL 做緩存，啟動就拉——先讀 DB 即刻顯示，
  背景刷新排名同當前 TF，之後低優先分批補其他 TF 同長歷史
  （1d/4h/1h 攞足 180 日，細 TF 攞 API 上限約 5000 支再長期累積；
  backfill 一次一個請求，唔同畫面搶）。保留期預設 **180 日**
  （設定頁 30/90/180 三選一，舊 3 日預設自動遷移做 180），
  prune 只刪保留期以前，但每幣每 TF 最新 300 支永遠保留。
  設定頁顯示 DB 路徑、已存蠟燭數同 DB 大小。
  `settings` 表存設定 + 每 scope 一行覆寫嘅最後排名；
  舊 `market_snapshots` 表啟動時自動 DROP。
- **Candle 數據按需攞**：`candleSnapshot` 一次過回 OHLCV，所以按需嘅
  真正分別係支數——牆只攞牆需要嘅 60–180 支（close+volume 畫線
  同紅綠量柱）；入 K 線頁嗰陣先向 HL 攞 300 支完整 OHLCV 長窗口
  （顯示 60–180 支），連 24h 高低都係嗰陣先攞。已攞嘅長窗口繼續用，
  唔重複攞。狀態列會講明攞咗咩。
- **左邊側欄導航**（2.1 新增，2.2 修黑邊：側欄底部掣闊跟 available
  width 計唔再撐爆 panel、separator line 關閉、clear colour 跟主題底色，
  淺色主題側欄邊界冇黑條）：▦ 多圖牆 Wall／☰ Top 48 選幣／📈 K 線
  （下面細字顯示當前幣）／⚙ 設定 Settings，active 高亮加左邊色條，
  側欄永遠展開固定 196px（2.4.1 移除摺疊/icon rail，舊 DB 摺疊狀態忽略）。
  側欄頂部 Hyperliquid Terminal 加 LIVE/STALE 狀態點；底部中英、
  太陽/月亮/電腦主題圖標掣同版本號。
  內容區頂部交易所 header：幣選擇器、價/24h 統計、市場選幣掣、TF、折點/格數（設定頁唔顯示）。
- **設定頁**（2.3 UI 升級）：分組卡片（外觀/圖表/數據/系統），每項左邊
  標籤加一句說明、右邊啱用控件——二/三/四選一用 segmented 分段掣
  （語言、主題、文字大小、預設市場/TF、欄數、折線點數）、
  開關用 pill switch（Volume、置頂、啟動最大化）、數值用 stepper 加減掣
  連單位（刷新間隔秒、保留日數）、動作掣（清除數據紅色二次確認、匯出 CSV）。
  **文字大小：自動／小／中／大**——自動跟視窗闊度平滑縮放（1440px 設計闊
  度 = 1.0，上下限 0.85–1.25），大中小係固定檔位；舊字體滑桿值自動遷移
  去最近檔位。全部存入 SQLite settings，重開保留，即改即生效，
  改完狀態列顯示「✓ 已儲存」。
- **中英 toggle**：側欄底部或者設定頁切換，全部 UI 文字雙語。
- **主題 toggle**：太陽（亮色）/ 月亮（暗色）/ 電腦（跟系統），
  跟系統讀 Windows registry `AppsUseLightTheme`。
- **主題色**：綠（預設）/藍/紫/橙/粉紅/青/金黃，設定頁外觀組色票圓點。

## 鍵盤快捷鍵（2.9.5）

| 鍵 | 動作 |
|---|---|
| `↑` `↓` `←` `→` | Wall 揀格（跨頁跟住游標）；List 上下揀行；Single 左右換幣、上下支數跳檔 |
| `Enter` | Wall 入游標格單圖；List／選幣列表入揀中幣單圖 |
| `T` / `Shift+T` | TF 循環切換 / 反向（工具列 TF 掣、側滾輪照舊） |
| `G` / `Shift+G` | Wall 格數循環 24 → 1 → 2×2 → 2×4 / 反向 |
| `1` / `2` / `3` / `4` | 打開 HL / Crypto / xyz Top 48／自選列表（再撳閂；列表開住時切換） |
| 打字母 | 開全市場搜尋；功能鍵 `L/M/P/T/G` 單打執行，280ms 內連打第二字改搜尋兩個字 |
| `L` | Wall ↔ List 切換 |
| `P` | Pause/Resume 輪播 |
| `Space` / `M` | 迷你／完整模式切換 |
| `Tab`（短按） | 直接循環切側欄頁面 Wall→List→Single→設定（跟拖曳次序）；`Shift+Tab` 反向 |
| `Tab`（長按） | 撳住顯示 cheatsheet，鬆開消失 |
| `Esc`（長按） | 入設定頁（鬆手唔退層） |
| `F1` / `F2` / `F3` / `F4` | Wall / List / Single / 設定 |
| `Esc` | 閂選幣列表；否則退一層／返多圖牆 |
| `Esc` `Esc` | 連撳兩下返 Wall mode |
| 滾輪 | 牆頁：折點 ±1 一格；K 線頁：顯示支數 ±1 一格（都係 60–180） |
| 滾輪／側滾輪 | hover 頂部欄分區控制（市場/TF/格數向下下一個；折點向上 +1）、跑馬燈捲動 |

底部快捷鍵提示欄按當前模式顯示上面相關鍵，設定頁外觀組可閂。

圖表互動：crosshair 磁吸最近蠟燭、OHLCV tooltip 跟隨游標唔出界、
拖曳平移有邊界、雙擊重置顯示支數；牆頁滾輪微調折點，K 線頁滾輪改顯示支數。
牆格/List 行 hover 高亮，右鍵菜單（去單圖／釘住／自選／開 HL 網頁／複製幣名）。
載入時骨架屏，STALE 喺側欄同狀態列明顯標示，錯誤訊息行狀態列唔彈窗。
狀態列左下角顯示 frame time（ms）。

## 架構

純 Rust，唔用 WebView、唔用 Vela（嗰個係 TypeScript WebGL 網頁庫）。

| 模組 | 用途 |
|---|---|
| `src/main.rs` | App 主體、數據刷新排程、Dock Loop |
| `src/wall.rs` | Wall View 格仔 |
| `src/chart.rs` | 自寫蠟燭/折線 renderer（egui painter，wgpu GPU 後端）、Volume pane、crosshair、縮放平移 |
| `src/settings_ui.rs` | 設定頁 |
| `src/i18n.rs` | 中英字串 |
| `src/theme.rs` | 光暗/系統主題 |
| `src/api.rs`（lib） | Hyperliquid 公開只讀 API client（ureq，native TLS） |
| `src/db.rs`（lib） | SQLite 儲存 |
| `src/model.rs`（lib） | Market/Candle/Scope、格式化 |
| `src/settings.rs`（lib） | 設定 load/save |

GUI：egui + eframe（wgpu GPU 渲染）。中文字體用系統字
（Windows 微軟正黑體 msjh.ttc），唔 embed 大字體檔入 exe。

數據：POST `https://api.hyperliquid.xyz/info`，無 key、無登入。
`metaAndAssetCtxs`（+ `dex:"xyz"`）做排名，`candleSnapshot` 攞蠟燭。
節流：meta 按刷新間隔（預設 20 秒）、蠟燭分批同時最多 3 個請求、
429 退避重試、斷線 STALE 保留舊數據、轉 scope/TF 丟棄遲到回應。

## SQL Schema

DB 檔案：exe 同目錄 `hyperliquid-terminal.db`（寫唔到就
`%APPDATA%\HyperliquidTerminal\hyperliquid-terminal.db`）。
舊版 `hlwall.db`（exe 同目錄或者 `%APPDATA%\HLWall\`）會自動遷移改名，
設定同緩存照用；由舊資料夾搬過嚟嘅話，將 `hlwall.db` 複製去新 exe
同目錄再開 app 就得。

```sql
CREATE TABLE candles(
    coin TEXT, interval TEXT, ts INTEGER,          -- ts = 開市時間 ms
    open REAL, high REAL, low REAL, close REAL, volume REAL,
    PRIMARY KEY(coin, interval, ts));
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT);
-- last_markets_hl / last_markets_crypto / last_markets_xyz:
-- settings 入面每 scope 一行 JSON 最後排名，覆寫唔累積（唔係歷史表）
-- market_snapshots（2.1 以前嘅排名歷史）啟動時 DROP TABLE IF EXISTS
```

設定頁喺邊：左邊側欄「⚙ 設定」（或者撳 F4，見 preview-settings-dark.png）。
Top 48 選幣：側欄「☰ Top 48 選幣」（或者 F2，見 preview-top48.png）；
或者撳 1/2/3 開對應市場列表（見 preview-picker.png）。

## 自己 build（Win11）

前置安裝（一次過）：

1. **Visual Studio Build Tools**：<https://visualstudio.microsoft.com/downloads/>
   下載「Build Tools for Visual Studio」，安裝時勾
   **「Desktop development with C++」** workload（入面要有 MSVC v143
   同 Windows 11 SDK）。呢個係 Rust MSVC toolchain 嘅 linker 來源。
2. **Rust**：<https://rustup.rs> 下載 rustup-init.exe，一路預設
   （stable-x86_64-pc-windows-msvc）。裝完關咗再開新 terminal。
   唔使裝 WebView2／Node／Python——egui 係原生 GUI。
3. 驗證：`cargo --version` 有輸出就得。

編譯（一鍵）：解壓 zip，入 `source\` 資料夾，雙擊 `build.bat`。
或者手動：

```powershell
cd source
cargo build --release --bin HyperliquidTerminal
# exe 喺 target\release\HyperliquidTerminal.exe，build.bat 會複製一份去 source\
```

第一次編譯要下載 crates 同編譯 wgpu，約 5–15 分鐘，之後增量編譯好快。

常見錯誤：

- `linker link.exe not found`：未裝 Build Tools，或者冇勾
  「Desktop development with C++」。補裝後重開 terminal。
- `cargo not found`：Rust 未裝，或者裝完未重開 terminal。
- SmartScreen 彈「Windows 已保護您的電腦」：exe 未簽名，
  撳「其他資訊 → 仍要執行」。
- 開 app 黑屏／wgpu 錯誤：更新顯卡 driver；或者用
  `set HLTERMINAL_RENDERER=glow` 再開，用 OpenGL 後備渲染。
- 冇數據顯示 STALE：檢查網絡／防火牆有冇擋 api.hyperliquid.xyz；
  公司 proxy 環境 set `HTTPS_PROXY=http://proxy:port`。

Linux/macOS cross-compile Windows exe：

```bash
rustup target add x86_64-pc-windows-gnu
# 裝 mingw-w64（apt install mingw-w64 / brew install mingw-w64）
cargo build --release --target x86_64-pc-windows-gnu
```

測試：`cargo test`（live API 測試：`cargo test -- --ignored live`）。

環境變量（開發用，舊 `HLWALL_*` 名仍然有效）：`HLTERMINAL_DB=路徑` 指定 DB；
`HLTERMINAL_SCREENSHOT=path.ppm` 數據齊後自動截圖並關閉；
`HLTERMINAL_VIEW=wall|focus|settings|top48`、
`HLTERMINAL_THEME=light|dark`、`HLTERMINAL_PICKER=hl|crypto|xyz`（開選幣列表）、
`HLTERMINAL_ACCENT=teal|blue|purple|orange|pink|cyan|gold`、
`HLTERMINAL_FONT=auto|small|medium|large`、`HLTERMINAL_POINTS=60..180`、
`HLTERMINAL_GRID=24|1|2x2|2x4`、`HLTERMINAL_PAGE=n` 預覽覆寫（唔寫入 DB）。

## UI 參考 / UI/UX 參考

授權逐個查過，詳情同版權聲明見 `NOTICE.md`。MIT/Apache-2.0 項目嘅
模式可以改寫引入；GPL 項目只學概念、自己重寫，冇複製 code。

| Repo | 授權 | 學咗咩 | 改寫引入定自己重寫 |
|---|---|---|---|
| emilk/egui | MIT/Apache-2.0 | SidePanel app 級導航、selectable segmented 掣、Mesh 批次渲染 API | 框架依賴；用法跟官方模式 |
| StarSparkleNova/manatee-file-manager | MIT | card-style 側欄：圓角 nav row、hover tint、可摺疊側欄記住狀態、teal accent | 視覺模式改寫（`nav_item` 自己寫，冇抄 code） |
| userFRM/egui-charts | Apache-2.0 | 圖表互動模型：crosshair 磁吸、游標中心縮放、平移邊界 | 評估後唔採用做渲染器（要 egui 0.37，stable 要 0.33.3，本 app 係 0.32，升級成個 GUI stack 風險大）；互動邏輯自己重寫 |
| SacredWizard/luxel | Apache-2.0 | 同上評估 | 較新未成熟，唔採用 |
| sinklon/depth | GPL-3.0 | 密集交易終端側欄佈局概念 | 只學概念，自己重寫，冇複製 |
| LuxAlgo Vela | Apache-2.0（TS/WebGL） | — | 唔採用（網頁庫，要 WebView） |

## 底層優化（2.1）同量度

- **渲染批次化**：牆每格折線同 volume bars、獨立圖蠟燭 body+wick，
  全部合併成 egui Mesh 一次過畫。Shape 數量：牆 24 格由約
  24×(60 量柱+1 線)=1,464 個 shape 降到 24×2=48 個 mesh（約 30× 少）；
  K 線蠟燭由約 180 個 shape（60 wick+60 body+60 量柱）降到 3 個 mesh。
- **Frame time**：狀態列即時顯示 EMA。VM 入面 Linux 版用 glow
  軟件渲染、真數據 24 格牆量到約 1–4 ms/幀（連數據到達嗰啲幀）；
  Windows wgpu GPU 路徑未喺真機量度，唔好當係 Win11 數字。
- **數據層**：SQLite WAL + `synchronous=NORMAL` + page cache；
  prepared statement 重用（`prepare_cached`）；蠟燭/快照批量 transaction
  upsert；`candles(ts)` 索引俾 prune 用；讀蠟燭只攞需要支數（LIMIT）。
  2.2 起唔再寫排名快照，meta 刷新只覆寫 settings 一行最後排名。
- **API**：全程共用一個 ureq Agent（連線池 keep-alive，唔再每請求
  新開 DNS+TCP+TLS）；同一幣同一 TF 請求去重（排隊中/飛行中唔重複飛）；
  最多 3 個並發；429 指數退避重試。
