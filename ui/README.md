# AITokenPool UI 原型（Static HTML Prototype）

纯静态 HTML + CSS + JS 原型，无框架、无构建工具、无外部 CDN 依赖。
浏览器直接打开即可浏览与演示。

## 产品模型（重要）

**一套产品，两种部署场景，角色区分**：

- **公共版**：部署在公网，任何人都能注册、分享 key、赚点数、消费别人共享的 key；
- **企业版**：部署在企业内网，管理员（IT）把采购的 key 放进池子、给成员分配点数；
- 两者的**功能集合完全相同**（市场 / 共享 / 钱包 / 交易 / 设置），不存在"企业版专属功能"；
- 差异只在**谁会主动分享**（公共版人人可分享；企业版只有管理员有动力采购/分享 key）；
- **角色是权限差异，不是产品差异**：管理员额外拥有"管理视图"（成员点数 / 共享概览 / 用量报表 / 组织管理 / 模型管理），运营者另有"运营视图"（平台运营），普通用户没有；员工就是普通用户，用同一套界面。

## UI 演化约束：尽量少用弹窗（v1.13 定案）

- **优先行内（inline）交互**：表单 / 编辑 / 确认优先行内展开（行内展开表单、可折叠面板、就地编辑），不用弹窗；
- 弹窗仅限真正需要聚焦 / 阻塞的场景（如删除确认）；**禁止弹窗嵌套**；
- 替代形态：行内二次确认（按钮变「确认？」）、toast + 撤销、行内下拉 / 独立页；
- **存量 modal 改造优先级**：
  - **P0 已行内**：上架表单（`#share-form-card` 行内卡片）、部门添加/编辑（`#dept-form-card` 行内卡片，v1.13 由弹层改造）
  - **P1 已行内（v1.14）**：充值（`#topup-card` 行内卡片）、申请加额（`#raise-card` 行内卡片）——钱包页点按钮原地展开、两卡互斥
  - **P2**：模型消费聊天（chat-modal）→ 独立页 / 行内面板
- 本原则与 docs/user-stories.md §4「UI 约定」对齐（原文的 1.1 节，已随文档精简合并到此节）。

本原型据此实现：单一登录入口（角色由账号决定），一套导航（仪表盘 / 模型市场 / 共享管理 / 钱包 / 交易记录 / 设置 + 管理员角色视图）。

## 如何浏览

**方式一（推荐）**：双击 `index.html`，用浏览器打开即可。

**方式二**：本地起一个静态服务器（可选）：

```bash
python3 -m http.server 8000 --directory ui
# 然后访问 http://localhost:8000
```

## 页面清单

登录页：单一入口（邮箱登录占位 + 「**使用 GitHub 登录**」），不做公共版/企业版二选一；提供「**游客浏览**」入口（US-1）。GitHub 那个入口走普通授权码流程，与设备码流程共用同一个身份落库函数（同一 GitHub 账号从任一入口进来都是同一账号、同一把 key；rant 2026-11-09T14:43:55 验收 5）。

**游客模式（US-1）**：未登录可点击「先逛逛市场」免登录进入模型市场——
- 游客可：浏览模型、搜索、厂商筛选、排序、查看点数价格；
- 游客不可：使用/消费模型（提示「请先登录」）、访问钱包/共享/交易/设置/管理视图（导航仅显示「市场」，其余页面点击提示需登录）；
- 登录后退出游客模式恢复完整导航；登出回到登录页（含游客浏览入口）。
- **游客外壳的侧边栏只收起「账号身份」**（头像 + 名字 / 余额），**主题切换**与**回到登录页的出口**都必须保持可达（C2182）。`setGuestSidebar` 因此只对 `.user-chip .avatar` / `.user-chip .chip-text` 打 `hidden`：既不藏整张用户卡（`#theme-toggle` 是它的**后代**，会被 `.hidden` 的 `display:none !important` 连带藏掉，而主题切换属于**设备偏好**），也不藏 `#logout-btn`（游客**唯一**能回到登录视图的控件 —— 藏掉它，游客撞进「使用 / 消费需登录」却无处可登，此后零请求）。形状由 `src/state_gate.rs::the_guest_shell_keeps_the_toggle_and_the_way_back` 与 `ui/index.html` **派生比对**（两枚必须保持可达的控件 + 用户卡里除它们以外的直接子元素），**零豁免清单**。⚠️ **射程**：门禁是**词法**的 —— 它证明「`setGuestSidebar` 寻址的选择器不会命中那两枚控件（或它们的祖先容器），且账号身份仍被收起」，**不**证明屏幕上那一刻真的可达（那是仓外 jsdom 探针的射程，仓内 CI 无 JS 运行器）；已知盲区＝父子关系由标记**缩进**派生（整文件重排版会让派生失准，阳性对照因此断言两枚控件的祖先链真的走出 `#app`）、只认逐行一个元素（同行嵌套的子元素不入模型）、`≤900px` 的窄栏 CSS 是另一条轴（那条规则对**所有人**藏 `#logout-btn`，与本轴无关）。

同一套界面（角色视图）：

1. 仪表盘 Dashboard — 点数余额、本月用量、共享收益、**本月点数变化（近 1 月按类型汇总收支：赠送/过期/收益/消费/充值/提现 + 净变化，取代静态"点数来源"分组）**
2. 模型市场 Marketplace — 模型浏览、**搜索（输入防抖 ~150ms + 关键词 `<mark>` 高亮 + 清空 × 按钮，v1.18 D）**、厂商筛选、排序（按价格/上下文）；可用性标注「多 key · 自动故障转移」（该模型配置多个上游 key，见 `docs/architecture.md` §3 模块表 `router.rs` 行）；每行「使用 / 消费」入口 → **真实消费调用**（`consumeModel()`：登录态 `POST /v1/chat/completions`，成功后刷新钱包与当前视图；余额不足 / 暂无可用 key 等由后端错误直接提示。聊天 Mock 是另一条路，见 §数据说明）
3. 共享管理 Sharing — 默认只显示统计 + 我的共享列表（key 脱敏展示，可**编辑**（复用同一张行内表单 `#share-form-card`，打开即预填该行当前值）/ 暂停 / 恢复 / 重新上架 / 彻底删除；列表展示「厂商 · Plan / 模型 · 可用时间段」，如「智谱 · GLM Coding Plan / glm-5.2 · 周一~周五 09:00-18:00」，未设置显示「全天」）；点击"＋ 添加 / 上架新 key"展开上架表单（**三级联动：厂商 → Plan → 模型**——内置已知 Plan 清单（阿里云百炼 / 智谱 / 火山方舟 / Kimi / MiniMax / DeepSeek / OpenAI / Anthropic / Google Gemini / xAI，每家含「API（按量）」= 按量计价的 key），选 Plan 后显示 Plan 类型（按量 / 订阅）；**可用时间段为结构化字段**：星期多选 chips + 起止时间（留空 = 全天不限），备注仅纯文本；须填 API Key，平台加密托管；分享者只填声明额度，单价由平台按模型定价自动计算并展示参考价），提交成功或取消后自动收起
4. 钱包 Wallet — 点数余额、**本月点数变化（近 1 月按类型汇总收支 + 净变化，与仪表盘一致）**、**充值入口（US-4：模拟流程——输入点数 → 余额增加 → topup 交易记录；文案注明"演示，真实支付后续接入"；提现仍 disabled）**、**申请加额（US-20：企业成员余额低时申请更多点数 → 提交后等待管理员审批，默认需审批）**；收支明细已去重，统一到【交易记录】（页内提供跳转提示）
5. 交易记录 Transactions — 消费/收益/充值/提现/赠送/过期（gift / expiry）唯一明细入口，Tab 筛选 + MRT 风格表格（列排序/列筛选/分页，与 Tab 叠加生效）
6. 设置 Settings — 账户、**API Key 管理（独占整行全宽，表格字段不挤压；完整增删改查：生成带名字、改名、**暂停/恢复**（暂停即停止服务、该行仍留在列表里可随时恢复；**当前登录用的那把 key 不能暂停**——它同时是会话凭据，按钮置灰并给出理由）、删除需确认「删除后该 key 立即失效」、按名字搜索（防抖+高亮+清空，v1.18 D）、一键复制完整 key——列表脱敏展示 atk_live_****xxxx，复制为完整值；file:// 下 clipboard API 受限时降级为选中+Ctrl/Cmd+C）**、通知、偏好
7. 用户反馈 Feedback — 普通成员的直接反馈入口：填写内容提交（`POST /api/feedback`，最多 2000 字），下方「我的反馈」列出自己提交过的每一条（时间 / 状态 待处理·已处理 / 管理员回复），数据来自 `GET /api/feedback`
8. 管理视图 Admin（管理员角色专属）— 成员管理（改部门：下拉可选部门或"未分配"；任意金额充值，正整数校验；新注册成员默认未分配部门；**加额申请审批（US-20：待审批列表 → 批准=成员余额+申请点数 / 驳回；申请默认需审批）**）、共享概览（哪些成员共享了模型、共享了哪些模型——「共享成员」与「共享模型」两张表 + 四张统计卡，一个搜索框同时过滤两张表，数据来自 `GET /api/admin/sharings`）、用量报表（按模型/成员）、组织管理（部门列表 + 部门增删改查 + 每月点数分配，含部门汇总统计，未分配成员不计入任何部门；**部门搜索（防抖+高亮+清空，v1.18 D）**；**添加/编辑部门用行内展开表单（`#dept-form-card`，名称+月分配，替代 window.prompt）**，删除有确认；**无「组织设置」表单**——组织名称 / 默认成员配额 / 开关均移除，"关闭外部注册"为部署配置项不在 UI 中）、用户反馈（`data-admin-pane="feedback"`）：成员提交的反馈表（成员 / 内容 / 状态 / 提交时间 / 操作）+ 三张统计卡，一个 `#fb-admin-search` 搜索成员或内容 + `#fb-admin-filter` 按状态筛选，行内可回复（`inlineForm`）、标记已处理 / 重新打开、删除（行内二次确认），数据来自 `GET /api/admin/feedback`、`PATCH/DELETE /api/admin/feedback/:id`）、模型管理（模型列表——厂商 / 模型 / 价格 / 上下文 / 读图——的增删改查即时生效，但只在本进程内有效（`config.toml` 的 `[[models]]` 是权威来源，改价与新增会在下次启动被 config 覆盖 / 删除）；添加 / 编辑用行内展开表单 `#model-form-card`；删除某模型后，仍指向它的 key 无法计价）。**无独立 Key 池管理**——管理员与普通用户一样通过共享管理页「上架 key」配置上游 key（共享列表即 key 池视图，可暂停/删除）
9. 运营视图 Operator（运营者角色专属）— 平台运营（运营者 = 宿主本人，职责最小化：① 运行概览——运行状态 / 用户数 / 共享 key 数 / 交易量 / 点数流入流出；② 用户充值——按用户名 / 邮箱**搜索（防抖+高亮+清空，v1.18 D）**定位，输入点数金额（可为小数）确认后余额增加永久有效点数并产生一条交易记录）

## 文件结构

```
ui/
├── index.html        # 入口（登录页 + 应用外壳 + 全部视图）
├── css/style.css     # 设计系统（深色主题 · 强调色 #4ecdc4 · 响应式预留 · v1.15 视觉美化）
├── js/api.js         # API 客户端（封装 fetch：api.get/post/patch/del，自动带 Bearer token；401 → 清 token 回登录页）
├── js/data.js        # 内嵌数据（仅游客市场 MARKET + 上架表单兜底 MODELS/PLANS/PROVIDERS/PROVIDER_LABELS；登录态 mock 已清零 v1.22）
├── js/i18n.js        # 语言包（零依赖，I18N zh/en 双词典 + t() + data-i18n 静态文案 + 后端错误映射）
├── js/app.js         # 交互逻辑（导航、筛选、表单、分页、Toast；v1.15 内联 SVG 图标 + 空状态组件）
└── README.md         # 本文件
```

## 视觉约定（v1.15，rant 2026-08-17T15:50:05 A 视觉美化）

- 侧边栏导航图标用**统一内联 SVG**（线性风格、同尺寸、currentColor，禁用 emoji 散落）；
- 卡片 hover 阴影/边框轻提升；表格**斑马纹 + 行 hover 高亮**；
- 空状态统一 `empty-state` 组件（图标 + 文案 + 行动按钮），禁用裸文本占位；
- 状态徽章统一带**语义色点**（ok/warn/danger/dim），配色与 `badge.*` 类一致。

## 交互约定（v1.16，rant 2026-08-17T15:50:05 B 交互优化）

- **toast 分级**：`toast(msg, "success" | "error" | "info")`——成功 / 失败校验 / 信息提示不同边框与文字色；
  - **调用点的分级必须取自这把尺子**（R92）：`toast()` 体里 `el.className = "toast" + (type ? " " + type : "")` **不校验 `type`** ⇒ 写一个没有 `.toast.<x>` 规则的词不是报错，是**静默退回基类样式**。忘记密码那条成功消息原本写的是 `toast(T("forgot.done"), "ok")` —— `"ok"` 是同一个 `if (r.status === "ok")` 的**判据字面量**被复用成了分级，而 `.toast.ok` 全仓没有规则（它只存在于设计原型），于是全应用唯一一条「成功」提示拿不到成功色。静态门禁 `src/state_gate.rs::every_toast_level_is_a_level_the_sheet_declares` 钉三件事（**每一件都从被测算的代码/样式表/文档里推导**，零手写名册）：① 每个 `toast(...)` 调用点的第二实参是**纯字面量**且落在「`.toast.<x>` 规则集合 − 函数体自己 `classList.add` 的状态类」里；② 该词表与本文档这一行写的契约**双向**相等；③ 反向 —— 每条分级规则都得有调用点用到（无死分级）。
  - ⚠️ **射程**：门禁是**词法**的 —— 它扫 `ui/js/app.js` 的源码文本（括号/字符串/注释/正则字面量感知），证明**词**与**规则**同源；**不证**屏幕上那一刻渲染出来的 class（那半归仓外 jsdom 探针：真 boot ＋ 真表单 ＋ 读 `#toast-wrap` 的 `className`）。**也不要**用「给样式表补一条 `.toast.ok` 同体规则」（调用点不动）来消掉它 —— 屏幕当场变绿，但词表里多出一个本文档没写的同义词，门禁照样拒（两条仪器都实测：探针 `B2`/`C3` 腿、门禁 `R2`）。
- **按钮 loading**：提交类按钮用 `withLoading(btn, fn)`（转圈 + 禁用，模拟反馈后恢复）；
- **标签所有权（R169）**：带 `data-i18n` 的静态控件，它的标签**归 markup 那个键所有**——临时的忙碌 / 反馈文案可以**另起一个键**，但**收尾必须回到该控件自己的来源**（捕获原值，或引用 markup 声明的键），不得写死另一个键。静态门禁 `state_gate::the_control_that_rests_owns_its_label` 钉三件事（**每一件都从被测算的制品推导**，零手写键名）：① 名册里**会写自己标签**的成员（今天恰一个：`#login-form` 的提交按钮 —— 出厂 `login.enter`，却把标签恢复成另一个键）**最后一次**写标签必须派生自该元素自己的来源；② `ui/index.html` 里**每个「提交按钮带 `data-i18n` 的表单」**（今天 5 个）都要**解得出恰好一个**提交处理器，且不得以别人的键收尾；③ 反向：会写标签的成员对同一按钮的标签写**至少两次**（忙碌 + 收尾），「把忙碌态删掉」不算合格。
  - ⚠️ **射程**：门禁是**词法**的 —— 它证「收尾的表达式与 markup 声明的键同源」；**不证**屏幕上那一刻渲染出来的标签（那半归仓外 jsdom 探针：真 boot ＋ 真 `submit`，读真渲染出的按钮文字，其中 `C4` 腿在**第一个 `await` 之前**采样，证明忙碌态真的发生过）。句柄只认本仓的主导写法 `querySelector('button[type="submit"]')`（今天 login / register / verify / share 四处）；`#forgot-form` 用的是 `querySelector("button[type=submit]")`（另一种拼法）⇒ 它**不计入**「会写标签的成员」，如实记录、不假装覆盖。**也不要**用「把 markup 改标成 `login.submit`」（两边自洽、门禁全绿）来消掉它 —— 探针 `D2` 腿按设计基线拒（那枚按钮就不再是原型印的那句话）。
- **复制反馈**：API Key 复制后按钮短暂变「已复制 ✓」（1.2s 恢复）；降级路径显示「请 Ctrl+C」；
- **键盘可达**：行内表单 Enter 提交、Esc 关闭行内卡片、打开时自动聚焦焦点。

## 行内组件约定（v1.17，rant 2026-08-17T16:57:17 A 清除原生弹窗）

- **禁用原生弹窗**：`grep ui/` 不得出现原生 confirm/prompt 调用；确认走 `confirmInline(btn, onConfirm, text)`（按钮变「确认删除？」红色态 `.confirming`，3 秒无操作或 Esc 还原，再次点击执行），输入走 `inlineForm(cell, opts)`（行内展开 input + 确认/取消，Enter 确认 / Esc 取消，`opts.validate` 失败走 `setFieldError`（红边框+行内文案），不使用 toast）；
  - **三条出口走同一件收尾（R117）**：`confirmInline` 上膛时挂三样东西 —— **覆盖按钮标签**的确认文案、`dataset.confirm` 标志、一条 **`document` 级 keydown** —— 外加一只 3 秒定时器；它有三条出口（再次点击 / 3 秒超时 / Esc），**每一条都得把上膛的东西收干净**：还原按钮**原来的**标签、撤下 `.confirming`、摘掉那条监听。修前收尾只挂在 Esc 那一条上（写的其实是 `revert()` ＋ 一句 `removeEventListener`，另一条出口够不着）⇒ 删除**失败**时（调用点不重绘）按钮一直念着确认文案、再点一次还把这句话记成「原标签」（此后连超时都还原不回来，**整会话不自愈**）；超时出口则每确认/超时一次攒一条监听，此后**任意一次 Esc** 让一串过期闭包按注册顺序逐个改写早已不是当初那个按钮的 `innerHTML`。上膛与确认是**两次独立调用**，后一次拿不到前一次的闭包 ⇒ 「原标签」与「那条监听」都记在**节点上**（与既有的 `_confirmT` 同址），收尾才能跨调用摘干净。静态门禁 `src/state_gate.rs::the_inline_confirm_disarms_on_every_exit` 钉六条规则（**全部从 `confirmInline` 自己的上膛写入派生**，零手写名册、零快照）：① 含收尾动作的块体闭包**恰好一个**，且它就是摘监听的那一个；②③④ 再次点击 / 超时 / Esc 三条出口**各自**都走到它；⑤ 撤下的那条就是挂上的那条；⑥ 还原的是按钮**自己的** markup（不是那句确认文案）。伴生四条：名册阳性对照、扫描器自证、六个变异体各只打翻它针对的那条规则、活树上给 ① 塞第二个收尾闭包必须变红。
  - ⚠️ **射程**：门禁是**词法**的 —— 它证「三条出口都走到同一个收尾、且收尾把该做的都做了」，**不证**屏幕上那一刻的标签与监听计数（那半归仓外 jsdom 探针：真 boot、真点删除按钮、包住 `addEventListener` 数 `document` 级 keydown）。也**不要**靠「在失败的调用点重新渲染」来消掉它 —— 屏幕当场变绿，而收尾仍只覆盖一条出口，门禁照样拒（修前树与四条竞争修法都实测）。
- 已覆盖：key 删除、共享下架、部门删除、模型删除（confirmInline）；API Key 新建/改名、运营者充值、成员充值（inlineForm）；新建 key 行内输入框在 `#ak-new-inline`（Enter/Esc 绑定）。

## 时间显示约定（v1.17，rant 2026-08-17T16:57:17 B 相对时间）

- **相对时间**：`timeAgo(s)` 按形态分支解析 —— 线上格式 `YYYY-MM-DDTHH:MM:SSZ` 与旧后端格式 `YYYY-MM-DD[ HH:mm[:ss]]`（两者按 UTC 解析）、以及 `MM-DD HH:mm`（默认今年、按本地解析；本仓已无该形态的生产者，见 `ui/js/app.js` 的 R131 注）；非标准格式原样返回，输出 `刚刚 / N 分钟前 / N 小时前 / 昨天 / MM-DD`。`timeCell(s, precise)` 输出 `.timeago` 单元格：默认主文本＝相对时间、`title`（hover）＝本地化的绝对时间；`precise` 两支相反 —— 主文本＝`fmtPrecise` 的本地精确时间、`title`＝相对时间。
- **统一使用**：交易列表（时间列）、加额申请列表、API Key 最近使用时间。这些时间戳**一律来自后端**（`dao::utc_iso()` 的 UTC ISO，契约见「时间戳：一律整串交给时间 helper」一节）；本仓**没有**、也不需要前端本地的「现在时刻」生产者——#94「零 mock 数据」删掉的正是那颗（见 `src/js_gate.rs` 的「声明了就有人读」约定）。
  ⚠️ **不含共享列表**：本行原写「共享列表（上架时间列）」，但该列**从未存在**（原型 `docs/prototype/aitokenpool-console.html:574` 与实现 `ui/index.html:338` 的 thead 均无时间列，`timeCell` 也只有交易/API Key/加额申请三个调用点）。后端 `GET /api/sharings` 自 C2015 起才返回 `created_at`，前端把它收进视图行的 `time` 字段（备用），但**未加列**——若要加列，需同时补 `share.col.time` 键与 8 列表头的 `colspan` 对齐。

## 表格数字列约定（v1.17，rant 2026-08-17T16:57:17 C 数字列对齐）

- **数字列**（价格 / 点数 / 已用 / 额度 / 余额 / 用量）统一 `<td class="num">` + 表头 `<th class="num">`：右对齐 + `--mono` 等宽 + `tabular-nums`，便于纵向扫读；时间列 / 状态列 / 文本列保持左对齐；
- 数据表格渲染器 `buildDataTable` 支持列配置 `align: "num"`（交易表 tokens / pts 已启用）；
- 金额一律 `D.fmt()`（整数千分位；小数位数以 `ui/js/data.js` 的 `fmt` 为准），禁止裸数字拼接。

## 键盘可达性约定（v1.17，rant 2026-08-17T16:57:17 D 无障碍）

- **焦点环**：全局 `:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }`；输入类控件（`.input` / `.th-filter`）已有边框高亮，`outline: none` 不叠加；
- **全局快捷键**（`document` keydown，输入框内不触发、Cmd/Ctrl/Alt 组合不劫持）：
  - `/` → 聚焦市场搜索 `#mk-search`；
  - 数字 **1–N** → 切换侧边栏视图（键位 = `NAV_ORDER` 下标 +1，**N = 该数组长度**：仪表盘/市场/共享/钱包/交易/管理/运营/设置；游客模式由 `switchView` 拦截提示登录）；
  - Esc → 关闭行内新建 Key（`#ak-new-inline`）；
  - Esc → 关闭消费对话框（`#chat-modal`）；
- **导航提示**：nav-item 补 `title`（"快捷键 N · 名称"）+ 右侧 `.nav-key` 键位角标（管理视图带「管理员」tag 时省略角标）。
- **键位只有一个真源**：角标 = 项在 `NAV_ORDER`（`NAV.flatMap(g => g.items)`）里的下标 +1，数字键处理器按同一数组取项，帮助面板印的数字区间也取自它（`"1–" + NAV_ORDER.length`，见下方「快捷键帮助面板约定」一节）。因此**渲染的每一项都必须取自 `NAV_ORDER`** —— 含游客分支（`NAV_ORDER.filter(it => GUEST_VIEWS.includes(it.id))`）：手搓一个同形字面量会让 `indexOf` 恒 -1，角标印 `0`（死键）、`title` 也跟着印 `Shortcut 0`，而真正生效的键游客看不到（C2141）。静态门禁 `src/state_gate.rs::the_sidebar_advertises_only_digits_that_work` 钉这个形状。

## 行内校验错误约定（v1.17，rant 2026-08-17T16:57:17 E 表单校验）

- **组件**：`setFieldError(input, msg)` 给输入框加 `.input-error`（红边框）并在其后插入 `.field-error`（红字小号行内文案），输入事件自动清除；`clearFieldError(input)` 手动清除；打开表单时重置；
- **覆盖**：充值自定义金额、申请加额（点数/原因）、部门表单（名称/配额/重名）、共享上架表单（API Key/厂商·Plan·模型·额度）；提交校验失败聚焦首个错误字段，不依赖 toast。
- **文案必须描述触发它的条件**：每条字段级错误说的是**它自己那个守卫**判定的条件（「空」与「太短」是两条规则、两句话）；同一把嗓子不得同时服务两类条件（`register.err.pass`＝「请输入密码」只服务「空」）。同一条规则在客户端与服务端必须用**同一句**：口令下限那句就是 `err.weakPassword`（服务端原话经 `I18N.mapErr` 的 `ERR_MAP` 落到它），客户端行内守卫直接引这个键，**不新造同值键**。静态门禁 `src/state_gate.rs::the_forgot_password_length_speaks_the_message_the_same_rule_gets_from_the_server` 钉这个形状（三条规则：至少有一个长度守卫 / 每个长度守卫都用**推导出来的**那个键 / 全文件没有键同时服务两类条件）。⚠️ **射程**：门禁只扫 `ui/js/app.js` 里**行内**写的 `if (<cond>) setFieldError(<field>, T("<key>"))` 这一种形态（跨行写、键经变量传、非 `T(...)` 的都在射程外，另行计数不参与分类）；它证的是**键**与规则同源，**不证**屏幕上那一刻的**值**（值与运行期归仓外 jsdom 探针）。

## 过渡动画约定（v1.17，rant 2026-08-17T16:57:17 F 视图过渡）

- **视图切换**：`.view:not(.hidden)` 播放 `viewIn`（opacity 0→1 + translateY(6px)→0，150ms ease-out）；每次从隐藏变为可见自动重放；
- **表格更新**：`.table tbody` 播放 `tbodyIn`（opacity 0→1，150ms）；整表重建（buildDataTable / 加额申请列表）新 tbody 节点自动播放；静态 tbody（market/sharing/api-keys/emp/dept/model/ops）在 innerHTML 更新后用 `pulseTbody(el)` 重启动画（style.animation=none → 强制 reflow → 还原）。

## 一致性约定（v1.17，rant 2026-08-17T16:57:17 G 细节一致性）

- **金额**：所有数字/金额一律 `D.fmt()`（整数千分位；小数位数以 `ui/js/data.js` 的 `fmt` 为准），侧边栏余额 / 统计卡 / 表格 / 钱包格式一致；已用/额度统一「已用 X / 额度 Y」；
- **按钮**：表格操作按钮统一 `padding:4px 10px;font-size:12px`，主操作用默认 `.btn` 尺寸；
- **行内编辑校验**：`inlineForm` 的 `opts.validate` 失败走 `setFieldError`（红边框+行内文案），与 E 项表单校验一致，不使用 toast 承载错误；
- 子文本（邮箱/模型等）统一 `font-size:12px`；单价措辞统一「点/1M」。

## 数据可视化约定（v1.18，rant 2026-08-17T18:06:09 A 仪表盘图表）

- **零外部依赖**：手写 SVG（`sparkline(values, opts)`），`--accent` / `--ok` / `--danger` 等现有 CSS 变量着色；每点带 `<title>`（hover 显示日期 + 数值）；
- **使用**：`lastDayLabels(n)` 生成近 n 天 MM-DD 标签；`dailySeries(days, filter)` 按天聚合交易点数；仪表盘「本月点数变化」画近 7 日净变化折线（渐变填充），「我的共享」画收益累计趋势（`--ok` 色，无数据保留空状态）；
- **一条序列一个词（一条事实一个名字）**：仪表盘「近 14 天消耗与收益」的**绿柱**画的是 `/api/transactions/trend` 的 **`income`** 列 —— 即方向白名单 `earn + topup + gift`（`src/routes/wallet.rs` 的 `TX_INCOME_TYPES`），**不是** `type='earn'`。它与交易页趋势卡是**同一条序列**，故两边必须用**同一个词**：图例 `data-i18n="dash.trend.income"` 与交易页图例 `tx.trend.metric.income` 的**包值逐字相同**（图中 tooltip 亦用同一键）。同屏那张 `dash.earnings`（「共享收益」）才是 earn-only，两者的名字**不得相同**。
  由 `state_gate::the_dashboard_trend_names_its_series_the_way_the_transactions_trend_names_it` 钉住。**射程（如实）**：该门禁是**词法**的 —— 它证「绿柱读的是 `income` 字段」「三个载体是同**一个键**」「该键与交易页那条同值」「earn-only 卡另有一名」，**不证**屏幕上那一刻的数值（那一半归 jsdom 探针）；扫描器不解析正则字面量与模板串。
- 样式 `.sparkline`（宽 100% / 高 38px）。

## 主题约定（v1.18，rant 2026-08-17T18:06:09 B 亮色主题）

- **双主题**：`:root`（深色默认）与 `:root[data-theme="light"]` 重定义全套颜色变量；**禁止硬编码颜色**——表格行边框/斑马纹、卡片 hover 阴影、确认态、spinner、遮罩均用语义变量（`--table-row-border` / `--table-stripe` / `--card-hover-border` / `--card-shadow` / `--danger-soft` / `--danger-text` / `--spin-track` / `--overlay`）；
- **切换**：侧边栏 `#theme-toggle`（日/月 SVG 图标按主题显隐）→ 设 `document.documentElement.dataset.theme`，`localStorage["atp-theme"]` 记忆；首次加载无记忆时尊重 `prefers-color-scheme`。

## 移动端表格卡片化约定（v1.18，rant 2026-08-17T18:06:09 C）

- **@media (max-width: 560px)**：`.table thead` 隐藏，行 → 卡片（border + radius + 间距），`td` 变 `label: value` 两栏（`td::before { content: attr(data-label) }`），操作按钮整行宽换行；
- **所有表格 td 必须带 `data-label`**（市场/共享/交易/设置 API Key/成员/部门/模型/运营者/加额申请）；`buildDataTable` 动态列自动用 `col.title` 作 label。

## 搜索增强约定（v1.18，rant 2026-08-17T18:06:09 D）

- **统一接线 `wireSearch(input, render)`**：所有搜索框（`#mk-search` / `#ak-search` / `#od-search` / `#emp-search` / `#ops-search` / `#model-search`）走**~150ms 输入防抖**渲染（连续输入只渲染一次，避免整表重绘闪烁）+ **「清空 ×」按钮**（有内容时显示；点击清空立即重绘并聚焦，不走防抖）；HTML 结构为 `.search` 包裹 `<input>` + `<button class="search-clear">`（v1.22 全站 UI 重设计对齐原型类名，原 `.search-box` 已更名）；
- **关键词高亮用 `hl(text, rawQ)`**：先 `esc()` 转义再对查询词**大小写不敏感**包 `<mark>`（正则转义用户输入，`& < >` 等字符与转义正文同构不错位）；无关键词返回转义原样（重置后自动清除）；
- **程序化清空用 `resetSearch(input)`**（值 + × 按钮态同步，不触发渲染；调用方随后自行重绘）——空状态「清除搜索 / 清除筛选」按钮已统一走此路径；
- `mark` 样式：`--accent-soft` 底 + `--accent-text` 字，双主题对比度达标。

## 动效与系统偏好约定（v1.18，rant 2026-08-17T18:06:09 E）

- **按压反馈**：`.btn:active:not(:disabled) { transform: scale(0.98) }`（配合 `.btn` 既有 `transition: all .15s`）；disabled 按钮不触发；
- **统计卡 hover**：`.stat-card:hover` `translateY(-2px)` + 边框/阴影提升（与 `.card:hover` 语言一致，过渡 0.15–0.18s）；⚠️ 2026-09-11 组件层（`75dcb2c` / #154）更正：本条原写 `.stat:hover` —— 那次改动删掉了 `.stat` 整族、改用原型规范名 `.stat-card`，样式表里**从未**保留 `.stat` 规则，今天按本条写 `class="stat"` 的元素不匹配任何声明；
- **数字跳动**：`bump(el)` 助手（remove `.bump` → reflow → add，重放 `@keyframes numJump`：`translateY(-3px) scale(1.02)`，0.35s）；**接入 3 处余额变化点**（共 4 次 `bump()` 调用）——钱包充值（`#side-balance` + `#wallet-balance`）、运营者给自己充值（`u.email === D.USER.email` 行内判断）、聊天消费扣款；⚠️ 2026-08-19 零 mock 重构（`89963f3` / #94）更正：本条原写「4 处」，多出来的那处是**加额批准** —— 它当时在本地 mock 分支里就地改 `D.USER.balance` 之后跳动，改成真实 API（`approveRaise()` 成功后只 `loadAdmin()` 刷新列表）时随本地改动一并消失；同一次重构把「运营者给自己充值」的守卫从具名布尔变量改成上面的行内比较式。`#side-balance` 为 inline 元素需 `display:inline-block` 才可 transform；
- **系统偏好**：`@media (prefers-reduced-motion: reduce)` 全局压 `animation-duration`/`transition-duration` 到 0.01ms、`animation-iteration-count: 1`、`scroll-behavior: auto`——**禁用过渡/动画但保留全部功能**；新增加动画时不得绕过此规则。

## 动态文档标题约定（v1.18，rant 2026-08-17T18:06:09 F）

- `document.title` **跟随视图切换**：`switchView` 内统一设置「`VIEW_TITLE[id]` · AITokenPool」（如「模型市场 Marketplace · AITokenPool」）；9 个视图全覆盖，未知视图回退「AITokenPool」；
- **默认「AITokenPool」**：DOMContentLoaded 初始化与登录页/无视图态回默认；HTML `<title>` 即「AITokenPool」；
- 游客受限视图被 `GUEST_VIEWS` 拦截时 `switchView` 提前 return → 标题保持不变。

## 其他细节约定（v1.18，rant 2026-08-17T18:06:09 G 收尾）

- **视图切换滚动复位**：`switchView` 内 `$("#main").scrollTop = 0`（`.main` 为 `overflow-y:auto` 滚动容器，渲染后复位）；新增视图切换入口都必须经过 `switchView` 以保证复位；
- **复制反馈**：`copyKey` 的 `flash(ok)`——复制成功按钮短暂变「已复制 ✓」（禁用 + 1.2s 恢复），降级路径「请 Ctrl+C」（v1.16 起，DOM 冒烟验证）。

## URL hash 路由约定（v1.19，rant 2026-08-17T20:39:30 A）

视图与地址栏 hash 联动，支持**收藏 / 分享 / 刷新恢复**（纯前端，零依赖，`pushState` 实现，不产生真实页面跳转）：

- **hash 格式**：`#/<view-id>`（view id 为 `VIEW_TITLE` 的键：`dashboard` / `marketplace` / `sharing` / `wallet` / `transactions` / `settings` / `admin` / `ops`）；
- **视图切换同步 URL**：`switchView(id)` 末尾调用 `syncHash(id)` → `history.pushState(null, "", "#/"+id)`；当前 hash 已相同则跳过（不重复入栈）；pushState **不触发 hashchange**，天然避免回环；
- **前进 / 后退跟随**：DOMContentLoaded 注册 `window` 的 `hashchange` → `viewFromHash()` → 与 `activeView` 不同则 `switchView(id)`（浏览器前进/后退时 URL 先变、事件后发）；
- **非法 hash 回仪表盘**：`viewFromHash()` 对 `#/xxx`（不是 `VIEW_TITLE` 的键）返回 `"dashboard"`；hashchange 处理器以 `{ sync: hashIsValid() }` 调用 `switchView`——**不重写 URL**（避免 pushState 污染历史、用户后退需要两次）；`#` / 空 hash → `null` 不动作；
- **刷新恢复**：DOMContentLoaded 先 `pendingHashView = viewFromHash()`；登录成功恢复 `pendingHashView || "dashboard"`（游客浏览 / 未登录态不冲突）；
- **游客拦截**：游客访问受限 hash（如 `#/settings`）→ `switchView` 内 `GUEST_VIEWS` 拦截（toast 提示），视图与 URL 均保持原状、不入栈新条目。

## 交易汇总卡约定（v1.19 → v1.23 改版，rant 2026-09-11T16:23:43 第 7 节）

- 交易记录页顶部为**汇总卡** `#tx-summary`（`.stat-grid` + 5 张 `.stat-card`，改用 PR3 通用组件层）：**消费 / 收益 / 点数变化 / Token 合计 / 记录数**，正数 `var(--ok)`、负数 `var(--danger-text)`、零值中性；
- **口径不变**（数据契约未动）：汇总值来自后端 `summary` 全量 SQL 聚合（无 summary 时兜底用 `filterRows(list, TX_COLUMNS, txTable.filters)`），**不受分页影响**；「记录数」取后端 `total`（真分页下即当前筛选条件下的全量**行数** —— 列表与它同源，一行可能是一个分钟桶，见「交易页列表从读模型取数」）；
- 工具栏右侧 `#tx-count` 同步显示 `tx.pager.count`（共 N 条），与汇总卡的记录数同源；
- 图表：`#tx-trend` 改用原型 `.trend` 双色柱状（消费 / 收益两柱 + `.legend`），数据源仍是 `/api/transactions/trend`；**x 轴按请求窗口补零，保证左→右时间递增且柱距恒定**（后端 GROUP BY 只返回有交易的桶，缺行会导致柱子左移——原型同款 bug 的根因）；
- 窄屏（≤560px）`.stat-grid` 两列、`.trend` 高度收紧。
- **按 API Key 用量**（rant 2026-11-12T14:13:23 验收项 ②）：汇总卡下方第二块是 `#tx-by-key`（一张小表：api-key 名 / 消费 / 收益 / Token 合计 / 条数），数据来自 `/api/transactions` 响应的 **`by_key`** 数组 —— 它由服务端用**与 `summary` 同一个 `where_sql`、同一份绑定**算出，所以「各行之和 == 汇总卡」不是靠前端把两份数据对齐出来的，结构上只有一份口径。分组键是**读模型视图的** `api_key_id`（不是汇总表的 —— 汇总表用 `0` 当 NULL 哨兵），条数是 `SUM(row_count)` 而不是 `COUNT(*)`；`api_key_id` 为 `null` 的那行是「没有 api-key 的交易」（供应商侧 earn / topup / expire / withdraw），**显式成组并排在末行**，丢掉它各组之和就对不上汇总卡。默认按消费点数降序，筛选与上方汇总卡完全共享（同一份载荷，不发额外请求）。
- **趋势卡四档**（rant 2026-09-23T21:03:32）：`#tx-trend-modes`（`.tabs > .tab`，形状复用 `#tx-tabs`）提供 **总点数（默认）/ 消费 / 收入 / 消费＋收入** 四档，四档**共用同一份载荷**（`/api/transactions/trend` 已同时返回 `net`/`income`/`expense`）⇒ 切档只重绘本卡，**档位不进 `txQuerySig()`、不接 `reloadTransactions()`**（否则每次点档多发一次请求、且四档不再同源）。
  - `net` 档＝**窗口内累计净变化**（自最早桶起逐桶累加 `net`，窗口起点为 0，可为负），故卡片标题/副标题换 `tx.trend.card.net` / `tx.trend.net.sub` **如实写明口径**——加了列筛选后绝对余额不可定义，不得暗示为余额水位；形态用 `sparkline()` **折线**、y 轴按 `|值|` 定标且**包含零基线**；
  - 其余三档保持柱状；归一化的 `max` **只按当前显示的系列**取（`txTrendValues()`），`title` tooltip 与 `#tx-trend-legend` **只陈述显示的系列**；
  - 档位**每次进入交易页复位为默认**，复位点写在 `switchView()` 的**视图入口**（不是 `renderView()`/`renderTxTrend()`——那两个还会被 `atp:langchange` 调用，挂上去切一次语言就静默重置用户档位，#660）；**不做跨会话持久化**。

## select 美化约定（v1.19，rant 2026-08-17T20:39:30 C）

- 全站 `select` **移除原生箭头**（`appearance:none` + `-webkit-appearance:none`），改用**自定义 SVG 下拉箭头**：`--select-arrow` CSS 变量（内联 data-URI，深色主题浅色箭头 `#aab6c8`、亮色主题深色箭头 `#55627a`，`url("data:image/svg+xml,…")` 内空格须 `%20` 编码）；
- `padding-right` 预留箭头空间（`select.input` 30px / `.th-filter` 24px / page-size 22px）；**hover / focus 边框同 input**（`var(--accent)`，focus 加 `box-shadow: 0 0 0 1px var(--accent)` 光圈）；`disabled` 态 `opacity:.55` + `not-allowed`；
- **覆盖所有 select 来源**：静态 `.input`（市场筛选、共享表单三级联动、设置页）、动态 `select.th-filter`（表格列筛选）、`select[data-page-size]`（分页器每页条数）；
- ⚠️ 注意：这些选择器的规则**必须用 `background-color` 而非 `background` 简写**（简写会把 `background-image` 置 none 抹掉箭头）；`select.input option { background: var(--bg-card) }`（下拉项深色）与 `select.input.input-error`（错误红边框）保持不动；
- ⚠️ `.th-filter` 自带 `width:100%`（表头列筛选需要撑满单元格），因此**工具栏里的直属 select 必须显式 `width:auto`**（`.toolbar > select`）——否则交易页时间范围下拉会拉伸到整行（C1978 视觉复查发现）。

## toast 队列约定（v1.19，rant 2026-08-17T20:39:30 D）

- 单例 `#toast` 已废弃 → 改为**队列容器** `#toast-wrap`（`index.html` 底部，初始为空）：`position:fixed; bottom:28px; left:50%; translateX(-50%)`，`flex-direction:column` 纵向堆叠，`gap:10px`，`pointer-events:none`（不拦截页面点击）；
- `toast(msg, type)` **每次创建独立 `.toast` 元素**（`document.createElement` + `appendChild`），不再覆盖旧消息；**上限 `TOAST_MAX = 3`**——超限同步移除最旧一条（`wrap.children[0]`）腾位；
- **独立生命周期**：每条到时（`TOAST_MS=2600`）加 `.out` 触发 `toast-out` 淡出动画（`TOAST_OUT_MS=200`）后 `removeChild`；互不影响、不共享定时器；
- **分级样式保留**：`.toast.success/.error/.info` 边框色 + 文字色与 v1.16 一致，77 个 `toast()` 调用点零改动；`.toast` 自身 `pointer-events:auto`（容器 none），为可交互 toast（如按钮）预留；
- 冒烟测试注意：DOM-stub 的 `classList.add` 只更新 `_classes` 集合、不同步 `className` 字符串——断言淡出态用 `_classes.has("out")`。

## 快捷键帮助面板约定（v1.19，rant 2026-08-17T20:39:30 E）

- **触发**：按 `?`（或 `Shift+/`，浏览器会给出 `e.key === "?"`）开合右上角行内卡片 `#help-panel`；**Esc 或再按 `?` 关闭**；关闭按钮 × 同效；
- **形态**：`position:fixed; top:76px; right:24px` 浮层卡片（非 modal、无遮罩、`z-index:950` 低于 toast），入场 `help-in` 动画；窄屏（≤560px）左右 12px 全宽、`top:68px`；
- **内容**：`renderHelp()` 渲染 4 行快捷键（`/` 搜索、`1–N` 视图、`Esc` 关闭/取消、`?` 帮助）+ 底部上下文行（当前视图 `VIEW_TITLE[activeView]` + 亮/深色主题）；
- **数字区间随登记表**（R93）：第 2 行印的 `1–N` 里 **N = `NAV_ORDER` 的长度** —— 它是「哪些数字键切视图」这个事实的**第三个广告位**（前两个是侧边栏角标与数字键处理器），三者必须同源。`HELP_KEYS` 声明在 `NAV_ORDER` **之前**（TDZ）⇒ 键值是**渲染时求值**的表达式，由 `renderHelp()` 求值（与同文件 `buildDataTable` 的 `col.title` 同型）；写死的 `1–8` 会在视图增删后与那两个广告位脱钩（#182 删掉处理器的写死上限、却把这一处**手抄**成 8）。静态门禁 `src/state_gate.rs::the_help_panel_takes_its_digit_range_from_the_registry` 钉这个形状；区间在屏幕上**真的是**几个数字由**仓外 jsdom 探针**钉（加第 9 个视图后看面板印 `1–9` 而不是 `1–8`）。
- **优先级**：全局 keydown 里帮助打开时 **Esc 先关帮助**（再关行内新建 Key），`?` 在 typing 守卫之后（输入框内不劫持）；`toggleHelp(force)` 支持强制开/关（close 按钮用 `toggleHelp(false)`）；
- **上下文行跟随它点名的事实**（R91）：`#help-context` 读的是两个**活事实**（`activeView` 与 `document.documentElement.dataset.theme`），而 `renderHelp()` 只在**打开**时渲染 ⇒ 三个事实的**改变处**各补一次刷新 —— 语言（`atp:langchange` 处理器，R94）、视图（`switchView`）、主题（`applyTheme`）—— 全部经**具名** `refreshHelp()`（一处声明，多处引用）；刷新**不关**面板，只是内容跟上来。守卫必须读 `toggleHelp` 用的那个 `classList` 频道（写成 `.hidden` 属性在此**恒假**，R94 实测）。`state_gate::the_help_context_line_follows_the_facts_it_names` 静态钉住这条：事实名册与写者名册**两侧都从代码派生**（不手抄），写者必须能沿调用图到达那个唯一的刷新器，且面板之外不得有第二处守卫；
- **kbd 键帽**：`.kbd` 样式（等宽、边框、底部 2px 立体），与 `.nav-key` 视觉一致。

## 市场行展开约定（v1.19，rant 2026-08-17T20:39:30 F）

- 市场表格每行首列（厂商）加 **`+`/`−` 展开按钮** `.row-expand`（小号等宽，hover accent）；点击在 **tr 下追加详情行** `.mk-detail`（`colspan=7`，浅底 `--bg-soft`，`tbodyIn` 轻动画，**行内展开不弹窗**）；
- 详情内容（`mkDetailHtml(m)`）：**Max tokens**（查 `D.MODELS` 同名模型的 `max`，未公布显示「未公布」）、**价格换算**（`1M tokens ≈ N 点` 按输出价 + 输入价/1M）、**上下文长度**（`D.ctxFmt`）、**可用性**（可用/繁忙；**有 `m.success` 才追加「· 成功率 N%」**，见下）、**高峰时段价**（仅 `m.peak` 显示，高峰输入/输出价按 `peak_input_per_m`/`peak_output_per_m`）、**多 key 自动故障转移**（仅 `m.multi` 显示，见 `docs/architecture.md` §3 模块表 `router.rs` 行）；
- **仅展开当前行**：`mkExpanded` 存展开模型 id（**数据态而非 DOM**，搜索/筛选 `renderMarketplace` 整表重建后仍保留）；点其它行自动收起，再点当前行收起；
- 事件在 `#mk-body` 现有 click 委托里扩展 `[data-mk-expand]` 分支（先于 `[data-use-model]` 判断）；
- 移动端卡片模式：详情 td 无 `data-label`（`td::before` 空）→ 整行仅展示详情内容，`mk-detail-grid` `auto-fit` 自适应列数。

## 登录页约定（v1.19，rant 2026-08-17T20:39:30 G）

- **视觉 polish**：`.login-form .input:focus` 加 `0 0 0 3px var(--accent-soft)` 聚焦光晕（深/亮主题通用）；⚠️ 2026-09-11 全站 UI 重设计（`e33bf2e` / #153）更正：本条原先记录的 `.login-card .logo`（52px 渐变微光）与 `.login-brand h1`（22px）已随「单卡片 → 左右分栏」删除 —— logo 现为 `.logo-tile` 圆角方块（无 ring），标题现为 `h1.lb-headline`（`clamp(30px, min(4.4vw, 6.2vh), 54px)`）；
- **行内校验**：空邮箱 →「请输入邮箱 / 账号」、空密码 →「请输入密码」（复用 `setFieldError`/`field-error` 组件：红边框 + 行内文案 + 聚焦首个错误 + 输入自动清除）；表单 `novalidate` 自管校验；输入框带 id（`#login-email` / `#login-pass`）；
- **记住我**：`#login-remember` checkbox → localStorage `atp-remember`（登录提交时存，DOMContentLoaded 时还原）；⚠️ 2026-08-19 演示数据清理（`35291b3` / #90，v0.6.0）更正：本条原写「小字显示演示账号」，那行演示账号提示已随演示数据一并删除 —— 今天登录表单再无演示账号文案；`ui/css/style.css` 的 `.demo-hint` 规则此后一直是**孤儿**（没有任何元素再带这个类），R132（2026-09-30）已把它连同 `.login-divider` / `.wallet-note` / `.sidebar #toggle-mode-btn` 一并删除；语言包键 `login.demo` 已进不可达日落清单；
- 冒烟测试注意：stub 中 `setFieldError` 依赖 `input.parentNode.querySelector(".field-error")` —— stub 的 parentNode 需实现该查询；`insertAdjacentElement` 记录插入元素供断言。

## 接入端点卡片约定（v1.19，rant 2026-08-17T20:44:18）

- 设置页 **`#endpoint-card`「接入方式 / API 端点」** 卡片，位于 API Key 卡片**上方**（先看端点再生成 key）；
- **三行端点**（v1.22 全站 UI 重设计对齐原型，rant 2026-09-11T16:23:43）：OpenAI Chat `/v1`（POST /v1/chat/completions）· OpenAI Responses `/v1`（POST /v1/responses）· Anthropic Messages `/anthropic`（POST /anthropic/v1/messages）——三条都是后端真实路由（`src/routes/mod.rs`），不是虚标：前两者共用 `/v1` base，协议路径不同；
- 每端点一行 `.endpoint-row`（原型三列栅格 `auto 1fr auto`，行间 1px 分隔线）：`.ep-tag` 协议标签（accent 小药丸）→ `.ep-url`（`--mono` 等宽、`user-select:all` 整段选中、可横向滚动）→ `.ep-copy` 复制按钮 → `.ep-desc` 说明小字跨第 2-3 列（支持的工具与协议路径）；
- **URL 数据**：`apiEndpoints()` 按 `endpointBase()`（`GET /api/config` 的 `public_url`，取不到则同源 origin）实时拼接，无静态域名；`.ep-desc` 文案走 i18n（`settings.ep.*.desc`，`data-ep-desc` 索引在 `applyEndpointUrls()` 里随语言刷新）；卡片内 `.ep-note` 说明端点来源；`.ep-steps` 使用步骤 ①②③（生成 key → 填 Base URL → 填 key）；
- **复制**：`copyEndpoint(i)` 复用 copyKey 的降级链（clipboard API → textarea+execCommand → 提示 Ctrl+C）与「已复制 ✓」flash（1.2s 恢复）；事件绑定 `document.querySelectorAll("[data-ep-copy]")`（bindEvents）；
- 窄屏（≤560px）：`.endpoint-row` 纵向堆叠，`.ep-url` `word-break:break-all` 自动换行。

## 首次引导 tour 约定（v1.20，rant 2026-08-17T20:46:57 A）

- **触发**：登录成功后 `maybeStartTour()`——`localStorage atp-tour-done === "1"` 则不触发；设置页 `#tour-replay-btn`「重新查看引导」随时重放；
- **4 步**（`TOUR_STEPS`，每步 `{view, sel, title, desc}`）：仪表盘 `#dash-stats` → 模型市场 `#view-marketplace` → 共享管理 `#view-sharing` → 钱包/设置 `#endpoint-card`；
- **结构**：`#tour-overlay`（半透明遮罩，点击=关闭）+ `#tour-ring`（目标 accent 高亮环，`getBoundingClientRect` 定位，`tour-pulse` 呼吸动画，reduced-motion 静止）+ `#tour-pop` 气泡（右上「跳过」、底部「上一步/下一步/完成」、计数 `n / 4`；`data-tour-action` 委托）；
- **行为**：步骤切换自动 `switchView(step.view, {sync:false})`（不入历史）；气泡定位视口内钳制；**Esc / 点外 / 跳过 / 完成 均关闭并写 `atp-tour-done=1`**（关闭即标记，之后不再出现）；
- 全局 keydown 优先级：**引导开时 Esc 先关引导**（再处理帮助/行内表单）；冒烟测试注意 stub 需给元素 `getBoundingClientRect`，登录须预填邮箱/密码（item G 行内校验拦截空值）。

## 可交互 toast / 复制后引导约定（v1.20，rant 2026-08-17T20:46:57 B）

- **`toast(msg, type, opts)` 扩展**：`opts.action = { label, onClick }` 时渲染为**内嵌按钮**（`.toast-action`，accent 药丸，hover 反色）并延长展示时长至 `TOAST_ACTION_MS=6000`（普通 toast 仍 2600ms）；无 action 时保持 `textContent` 路径（零回归）；
- **复制 API Key 成功**（`copyKey` 的 `okToast` 路径，含 clipboard 成功与 execCommand 降级成功）→ toast「已复制…」+「配置接入端点 →」按钮；
- **`gotoEndpointCard()`**：`switchView("settings")`（幂等，已在设置页保持）→ `#endpoint-card` 加 `.ep-flash`（accent 光圈闪烁 0.8s ×2，重放时 remove→reflow→add）→ `scrollIntoView({behavior:"smooth", block:"center"})`；
- 与 20:44:18 端点卡片联动：复制 key → 跳转端点卡片 → 填 Base URL 闭环。

## 表格密度切换约定（v1.20，rant 2026-08-17T20:46:57 C）

- 设置页「偏好」区**「表格密度」**两档单选：`#density-comfortable`（舒适，默认）/ `#density-compact`（紧凑），name 统一 `density`，`.density-options` 纵向布局；
- v1.22（rant 2026-09-11T16:23:43）：「偏好」新增**主题下拉 `#prefs-theme`**（与右上角/侧边栏切换按钮共用 `applyTheme()`，localStorage `atp-theme` 记忆）与**默认模型下拉 `#prefs-model`**（选项来自真实 `/api/models`，在 `renderPrefModels()` 里填充，未加载时只有「未设置」）；「账户」改为昵称（`/api/me` 真实昵称）+ 只读邮箱（登录账号，无后端改邮箱接口）；三个卡片用 `.card-grid-3`（原型三栏），API Key 卡片用 `.spread` 把「生成新 Key」提到卡片标题右侧；
  - ⚠️ C2148 更正：`#prefs-model` 与昵称**都没有消费者**（下拉无监听/无存储键，昵称无后端写路径），
    现按「能力未开放」的仓内成例标成惰性；见下文「设置卡片里的控件」一节。

- **localStorage `atp-density`**（`"comfortable"` / `"compact"`，无值默认 `comfortable`）：启动时 `applyDensity(getDensity())` 还原并勾选对应 radio；`change` 事件 → `applyDensity(value)`（`#app` 加/移 `.density-compact` 类 + 写 localStorage，try/catch 兼容隐私模式）；
- 修饰类**只加在 `#app`**，通过 `.density-compact .table …` 选择器全站生效：紧凑档 `th/td` padding `4px 8px`、`td` 字号 12px、`th`/行内按钮 11px；舒适档不写任何规则（默认样式零回归）；
- 新增表格无需改动——继承 `.table` 即自动响应密度；冒烟测试断言走 `#app` 的 `_classes.has("density-compact")` 与 radio `checked`。

## 市场「最近使用」约定（v1.20，rant 2026-08-17T20:46:57 D）

- 位置：市场页工具栏计数下方 `#mk-recent` 行（`recent-label` + `.chips` 容器 `#mk-recent-chips` + 「清空」按钮 `data-mk-recent-clear`），无记录时 `hidden`；
- 数据：**localStorage `atp-recent-models`** = 最近模型**身份串**（`provider/model`）数组（JSON），**最多 5 个**、**去重**（`markRecentUsed(key)`：先滤掉已存在再 `unshift` 置顶，`saveRecentKeys` 截断 5）；`getRecentKeys()` try/catch 容错 ＋ **只认身份串**（旧版本存下的下标按空处理、一次性丢弃）→ 空数组；
  - ⚠️ C2138（#255）更正：本节原先记录的「`id` 数组」口径已作废 —— 当时的两个助手已改名为 `getRecentKeys`/`saveRecentKeys`，存储值由**数组下标**改为**身份串**；详见下文「模型身份：`provider/model`，不是数组下标」。
- 渲染：`renderRecent()` 把身份串按 `find((x) => modelKey(x) === key)` 映射为 `.chip` 按钮（`data-recent-model`，找不到模型则跳过），写入 chips 容器并同步 `#mk-recent.hidden`；**`renderMarketplace()` 末尾调用**（进市场即还原）+ **`openChat()` 内 markRecentUsed 后立即调用**（使用后即时更新）；
- 交互：`#mk-recent` click 委托——`[data-recent-model]` → 游客 toast「请先登录」/ 否则 `openChat(c.dataset.recentModel)`；`[data-mk-recent-clear]` → `saveRecentKeys([])` + `renderRecent()`（行隐藏）；
- 样式：`.recent-row`（flex 换行，label 次要色）+ `.recent-row .chip:hover` accent 高亮（复用 `.chip` 基础药丸）；冒烟测试注意 stub 需给 chip 元素 `closest("[data-recent-model]")` 返回自身。

## 交易记录导出 CSV 约定（v1.20，rant 2026-08-17T20:46:57 E）

- 入口：交易页 page-head 右上 **`#tx-export-btn`「导出 CSV」**（`.btn.btn-secondary.btn-sm`），`bindEvents` 绑 `exportTxCsv`；
- 数据范围：**当前筛选可见行** = 服务端按 tab + 列筛选返回的行（**列筛选只有服务端一个实现**：`TX_COLUMNS` 每个带 `filter` 的列都声明 `serverFilter: true`，见 C2114）；导出与表格共用 `filterRows(list, TX_COLUMNS, txTable.filters)`，而该调用对已声明 `serverFilter` 的列**不生效** ⇒ 导出的行 = 表格显示的行；无数据 → toast info 不导出；
  ⚠️ 不要在客户端再筛一遍：请求侧 `txFilterParams` 会 `trim()`、服务端用 SQL `LIKE`，与本地子串比较的语义不同，重复筛选会把服务端认可的行删掉（表格空、计数与汇总卡却仍有数 —— 见 C2114）；
- **各列与表格单元格同口径**（C2054 点数 / C2111 时间）：时间列走渲染单元格的同一个 `fmtPrecise(t.time)`（本地精确时间），**不**直接写视图行的 `t.time`（库内 UTC 串，`txsToView` 不转换）——否则同一行在表里是 `23:04`、在导出文件里却是 `15:04`（东八区；西半球反向）。`#139`（rant 2026-08-24T12:38:44）把单元格改成当地时间展示时，漏了导出这个消费者；
- 格式：**UTF-8 BOM**（`"\uFEFF"` 前缀）+ `\r\n` 换行 + 表头 = **表格的列名**（`exportTxCsv` 里那串 `T("tx.col.…")`，与 `TX_COLUMNS` 各列的 `title()` **同键同序** ⇒ 随语言、与表头一致；此处**不复述**列名 —— 复述即同一事实的第二个载体，会随列增删静默陈旧）；类型用 `TX_TYPE` 中文映射；点数正负号原值；字段含 `,`/`"`/CR/LF 按 **RFC 4180 §2.6** 双引号转义（`cell()` 助手）——**CR 必须在内**：记录分隔符是 `\r\n`，一个带裸 CR 的字段漏引号就会把一行切成两行（C2167）；
- 下载：`Blob(type="text/csv;charset=utf-8")` → `URL.createObjectURL` → 临时 `<a download>` click → `remove()` → `setTimeout 1s` revoke；文件名 **`aitokenpool-transactions-YYYYMMDD.csv`**（`new Date()` 本地日期）；
- 冒烟测试注意：stub 需给 `document.createElement("a")` 返回带 `click()`/`remove()` 的元素并捕获 `href`/`download`，`URL.createObjectURL` 捕获 Blob（`arrayBuffer()` 首 3 字节 EF BB BF 验证 BOM——`blob.text()` 会按规范剥掉 BOM）；列筛选联动可注入 `#tx-table` 的 `querySelectorAll(".th-filter")`/`querySelector('[data-filter-key=…]')` 假输入并 fire `input`。
- **CI 覆盖**（`src/state_gate.rs::the_csv_cell_escaper_quotes_every_rfc4180_special`，四条规则各有独立的牙）：①a 转义器的字符类**恰**含 `"` `,` CR LF 四元素（漏 CR 的写法在这里红）；①b 那处 `.test(` 的结果确实被当**条件**用（挡「留着字符类、把判定丢掉」这种半修）；② 全站**唯一**一处引号字符类实现（挡第二份 CSV 口径）；③ 反向 —— 不许退化成「恒加引号」（`/[",\r\n]|/` 这种词法上元素齐全、语义上匹配空串的逃逸，只有这条规则有牙）。判别式由 `the_csv_escaper_scanners_have_teeth` 用**合成输入**自证：「取不到 / 取到多处 / 元素不全 / 判定被丢 / 语义退化」五种形态必须报**不同**的错（坑 #291），且元素分词器按元素 token 比、不吃子串匹配的亏（`\r\n` 里含 `\n` —— 坑 #333）。
  ⚠️ **射程**：门禁是**词法**的 —— 它证明字符类的**元素**与三目式的**形状**，**不**求值 JS 正则的语义细节（`-` 的位置、`\r` 在 JS 里确为 CR），也**不**证明导出的文件真的能被解析器读回。后一半归运行期探针：jsdom 驱动真 `#tx-export-btn`、捕获交给 `URL.createObjectURL` 的 Blob、按 RFC 4180 读回 —— 带裸 CR 的字段必须仍落在**同一条**记录里、每条记录**恰 11 列**、单元格原样往返；`/[",\n]/` 的树上是 4 条记录、宽度 `[11,11,3,9]`。

## 交易表分页器窗口约定（R167，2026-09-19）

- **窗口形状**：页数 > 9 时分页器渲染为 `1 … p-1 p p+1 … N` —— 省略号**只在真的有间隙时**出现。
  窗口由 `pagerButtons` 里那行循环定义（左端 `page - 1`、右端 `page + 1`，两端分别夹在 `2` / `pages - 1`）。
- **两个省略号判据必须从窗口边界推导**（不是各自拍的常数）：左侧 `page > 3`、右侧 `page < pages - 2`。
  旧值 `4` / `pages - 3` 比窗口**紧一格**，于是在 `page = 4` 与 `page = pages - 3` 两处**印出相邻页码
  却不放省略号**，吞掉一个真实存在的页码；而省略号是不可点的 `<span>`（`user-select:none`）、全仓也没有
  prev/next ⇒ 用户无从知道那一页还在不在。
- **门禁** `state_gate::the_pager_window_and_its_ellipsis_guards_agree` 是**推导式**（不是快照，见坑 #469）：
  从循环取出窗口半宽 `A`、`B`，要求左判据 == `A + 2`、右判据 == `B + 1` ⇒ 它接受任何**自洽**的窗口，
  拒绝把这一次编辑的字面量写死的断言。

## 数据表格键盘导航约定（v1.20，rant 2026-08-17T20:46:57 F；2026-09-13 改为 DOM 派生，去名册）

- **作用表 = 从 DOM 派生，不维护名册**：任何 `<tbody>` 里的数据行都可导航（`mk-body` / `share-body` / `api-keys` / `emp-body` / `dept-body` / `model-body` / `ops-body` / JS 建的 `raise-requests` 表，以及 `tx-table` 内动态建出的 tbody）。新增数据表无需登记，重绘也无需重新绑定——此前是一份手写 id 名册，`model-body` 漏登记即导致重试死键 + 无键盘导航；
- **激活**：① 点击表格行（**document 级**一次性 click 委托，容器 `kbdTbodyOf(e.target)` = `closest("tbody")`，行取 `closest("tr")`，跳过 `.mk-detail`）；② 直接按 ↑/↓——`kbdContainerFrom(t)` 同样按 `closest("tbody")` 解析（键盘事件目标通常是 body ⇒ 沿用 `kbd.c`；`kbd.c` 若已被重建（`isConnected === false`）则视为未激活）；
- **键位**：`ArrowDown/Up` → `kbdMove(dir, c)` 行高亮 `.row-active`（accent 左侧竖条 `inset 3px 0 0` + `--accent-soft` 底），未激活时 ↓ 首行 / ↑ 末行，`scrollIntoView({block:"nearest"})`；`Enter` → `kbdEnter()` 点击行内首个可用 `button.btn:not(.row-expand)`（disabled 不触发）；`Esc` → `kbdClear()`（无高亮时落到原逻辑：关帮助/行内表单/引导）；
- **高亮即身份（R173）**：键盘的「当前行」以**行自己的高亮类** `.row-active` 为身份，不以记住的**下标**为身份 —— `kbdEnter()` 只在目标行**自己**带 `.row-active` 时才执行其主操作（重绘换掉 `innerHTML` ⇒ 高亮随旧元素消失 ⇒ 任何重绘自动失效），`switchView()` 在被接受的角色/访客守卫**之后**调用 `kbdClear()`（被拒绝的切换不得清除）。门禁 `state_gate::the_keyboard_row_action_follows_the_highlight_not_the_index` 按此校验（射程：`kbdEnter` 的目标解析 ＋ `switchView` 的清除调用 ＋ `kbdSet` 仍是唯一装填者）；
- **守卫**：typing（INPUT/TEXTAREA/SELECT/contentEditable）与 meta/ctrl/alt 组合键不拦截；`?`、数字键视图切换、Esc 原有优先级（引导 > 帮助 > 行内新建 Key > 消费对话框 > 表格高亮）均不受影响；
- **每个浮层守卫读该元素**自己**的隐藏机制**（R168，由各自的关闭函数推导）：`#help-panel` / `#chat-modal` 用 **class**（`classList.contains("hidden")`），`#ak-new-inline` / `#dept-form-card` / `#model-form-card` / 充值·加额卡用 **属性**（`.hidden`） ⇒ 判「开没开」必须读对那一个，写反会让守卫恒真、把 Esc 变成无条件捕获。 门禁 `state_gate::the_escape_contract_reaches_every_dismissible_overlay` 按此**推导**校验。
- 冒烟测试注意：导航容器由真实 DOM 的 `closest("tbody")` 解析（不再比对 id）⇒ 旧 stub（`qs(sel)` 返回带 `#` 前缀的假 id）不影响它，但事件目标须是真实 DOM 节点；Esc 分支链依赖 `#ak-new-inline`、`#help-panel` hidden 预置 + `atp-tour-done=1`（防 tour 拦截）。

## 品牌与登录页氛围约定（v1.20，rant 2026-08-17T20:46:57 G）

- **favicon**：`ui/index.html` `<head>` 内 **inline SVG data URI**（`rel="icon" type="image/svg+xml"`）——渐变圆角方块（`#4ecdc4→#2a9d8f`）+ AT 文字，零外部文件；URL 编码（`%23`=#、`%3E`=>、`%3C`=<）；
- ⚠️ 2026-09-11 全站 UI 重设计（`e33bf2e` / #153，rant 2026-09-11T16:23:43 PR2）更正：本节原先记录的三件氛围装饰已随「单卡片 → 左右分栏」一并删除 —— `.login-view::before`（44px 网格 + 径向 mask）、`.login-view::after`（accent 微光圆）+ `login-float`（10s 动画）、`.logo` 的 accent 描边 ring + `.logo::after` 内高光。这四个选择器在本文件之外（`ui/index.html` / `ui/css/style.css` / `ui/js/`）**零命中**，只剩本文件还在复述；今天登录页的氛围 = 左栏品牌叙事区 `.login-brand`（`.eyebrow` / `h1.lb-headline` / `.lb-points` 卖点药丸 / `.gw` 端点卡）+ 右上角毛玻璃主题切换 `.login-theme`，logo 是 `.logo-tile`（`linear-gradient(135deg, color-mix(in oklch, …))` 圆角方块，无 ring、无 `::after`）；
- **reduced-motion**：全局规则仍在（`ui/css/style.css` 的 `@media (prefers-reduced-motion: reduce)` ⇒ `animation-duration:.01ms !important` + `animation-iteration-count:1 !important`），全站动画自动静止、登录页无需单独规则（`login-float` 已不存在，本条不再指向具体动画）；
- 冒烟测试以结构断言为主（favicon data URI 含渐变/AT、reduced-motion 覆盖）。

## 数据说明

- 点数规则与机制细节见 `docs/user-stories.md`（v1.8：机制说明不再进入面向用户的界面文案）；UI 只呈现结果（余额数字、模型价格点数、交易金额/类型/状态、可用/繁忙）
- 消费模拟（聊天 Mock）按 输出参考价 × 0.19M tokens 计费，扣减小数点数（US-6）
- 上架单价不由分享者手填：单价是模型×厂商的客观属性，平台按模型价格表自动计算（参考单价 = 该模型输出价 点数/1M）；模型无定价数据时给出"按默认价"兜底，不报错
- 市场模型带 `multi` 标记：表示该模型配置多个上游 key → 标注「多 key · 自动故障转移」（见 `docs/architecture.md` §3 模块表 `router.rs` 行：多 Provider 选择 / 粘性 / 静默故障转移——原文的 v0.2 / 4.2.1 节，已随文档精简合并到此节）
- 上架需提交 API Key（password 输入）：平台加密托管、仅用于代理调用；共享列表只展示**服务端**的脱敏值（`src/routes/sharing.rs::mask_upstream_key`，如 `sk-****1234`），前端原样印出、不展示明文
- 删除 = 彻底下架（key 从平台移除，不可恢复）；暂停 = 临时不接单，可恢复
- 登录态数据全部来自后端 API（`ui/js/api.js`）；`data.js` 内嵌数据仅限游客市场浏览与上架表单兜底（见 v1.22 约定），无后端依赖的纯静态浏览不再成立

## 共享页「本月新增」卡约定（v1.24，C2015）

- 共享管理页统计区 `#share-stats` 由 3 张卡扩为 **4 张**（对齐原型 `docs/prototype/aitokenpool-console.html:1197`）：在架 Key / 累计收益 / 已用量 / **本月新增**；
- **数据源**：`GET /api/sharings` 自本次起返回每行 `created_at`（UTC ISO，带 `Z`；走既有 `dao::utc_iso`，与 `api_keys.created_at` 同口径）；
  ⚠️ `sharing_row()` **按下标读列**，两个调用点（`list` / `patch`）的 SELECT 列清单必须逐字一致 ⇒ 新增列一律**追加在末尾并同改两处**，否则字段静默错位；
- **月份口径 = UTC，且只在一处计算**：视图行上的 `month` 由 `utcMonth(created_at)` 取 `YYYY-MM`，与后端 SQL 的 `strftime('%Y-%m', …)` 同源（ops/wallet/admin/org 全站聚合口径一致）；当前月键取 `new Date().toISOString().slice(0,7)`。
  **不得**改用 `getMonth()`（本地月份）——那会让每月 1 日 00:00–08:00（UTC+8）的本页数字与同页其它统计不一致；
- **副标题不复刻原型**：原型写死 `deepseek-v4-flash`，而该卡聚合的可能是多个模型（原型自己的表格就渲染多行）⇒ 单个模型时显示该模型名，多个时显示 `share.stats.newthis.sub`（多个模型），为空时显示 `share.stats.newthis.none`；
- 拿不到 `created_at` 的行**不计入**（宁可少报不误报）；`Live.sharings` 未就绪时统计区整体清空（沿用零 mock 降级）；
- 新键（zh/en 各 3 个）：`share.stats.newthis{,.sub,.none}`。

## 登录态零 mock 约定（v1.22，rant 2026-08-19T15:54:06 系统性清理）

- **铁律**：登录态（`loggedIn()`）任何视图**不得渲染 `data.js` 的 `D.*` mock 数据**；mock 仅限游客模式（`GUEST_VIEWS = ["marketplace"]`，且市场模型列表登录态用 `GET /api/models` 真实数据）；
- **统一降级模式**：登录态 `Live.x ? view(Live.x) : loadError(空态+重试)`——绝不 fallback 到 `D.*`；失败渲染 `loadErrorHtml`（div 容器）或 `loadErrorRow`（tbody 容器，`<tr><td class="empty-cell">` 包裹，避免 div 直接进 tbody 被浏览器提升到表外破坏布局与重试委托）；重试按钮 `data-live-retry` 由 `setLiveError(容器, html, loader)` 委托——**渲染方写下降级态时把 loader 一并交出**，容器上一次性的 click 委托（`WeakMap` 存 loader、`WeakSet` 记已绑定，重建不重绑）负责分发。谁渲染降级态谁负责传 loader ⇒ 新增表格无需在名册里登记（漏登记 = 重试按钮点了没反应）；
- **已清零路径**（原 10 处 mock 泄漏）：仪表盘统计（`D.TRANSACTIONS` 聚合）→ 登录用 `/api/wallet` + `/api/dashboard`，未就绪显示 0；月度聚合/sparkline → 登录用 `Live.dashboard.series`，未就绪净 0 空行；交易页/CSV 导出 → 登录失败空态；API Key 设置 → 登录失败空态（生成/改名/删除已走真实 API）；管理视图成员 → 登录失败空态；用量报表 → 登录失败空态；部门管理（CRUD 已真实 API，移除本地 push/splice）；运营者（runtime/users）→ 登录失败空态；加额申请（提交/审批已真实 API）；上架表单（登录已 `POST /api/sharings`，游客无上架权限移除 mock 分支）；
- **`data.js` 保留对象**：`MODELS`（上架表单定价兜底）、`PLANS`（上架表单兜底，登录用 `/api/plans` 单一真源）、`PROVIDERS` / `PROVIDER_LABELS`（厂商枚举/显示名）、`MARKET`（游客市场浏览；`multi`/`success` 虚构字段已移除——登录态 `multi = available_keys >= 2` 真实计算，成功率后端暂无字段不再展示）、`USER`（会话存储：登录后由 `/api/me` + `/api/wallet` 覆盖，初始值不渲染）；
- **已删除对象**：`TRANSACTIONS` / `SHARINGS` / `API_KEYS` / `EMPLOYEES` / `DEPARTMENTS` / `USAGE_MODEL` / `USAGE_EMP` / `OPERATOR_USERS` / `RAISE_REQUESTS`；
- **市场行**：登录态 `ctx` 来自 `/api/models` 新增的 `context_window` 字段（dao `list_models_with_availability` 已补）；厂商筛选下拉按数据源重建（登录=`/api/models` 真实厂商、游客=`D.PROVIDERS`）；
- **兼容防护**：残留的游客分支读取 `D.TRANSACTIONS || []` / `D.SHARINGS || []`（对象已删，防止登录页首帧空引用）；聊天模拟（`sendChat`）为 P2-D 候选（chat-modal 流式网关），不再写 `D.TRANSACTIONS`；
- **验收**：干净库登录 → 仪表盘/市场/共享/交易/设置/管理/运营全部为真实数据或空态，无 mock 数字（如 32,800/100,000、+1,611、51,200/80,000）；`grep -n "D\.[A-Z_]" ui/js/app.js` 仅剩游客/表单兜底与会话存储引用。

## 界面国际化 i18n 约定（v1.21.1，rant 2026-08-18T20:49:22 + 21:40:10 去中英混排）

- **语言包**：`ui/js/i18n.js` 零依赖 IIFE，`I18N = { zh, en }` 双词典（zh/en 双份，**键数由 `src/i18n_pack.rs` 的阳性对照常量拥有**，此处不复述——复述即同一事实的第二个载体，会随包变动而静默漂移；覆盖导航/登录/视图标题/通用/仪表盘/市场/共享/钱包/交易/设置/管理/运营/聊天/游客/相对时间/帮助/tour/主题/错误映射）；`window.t(key, vars)` 查当前语言，**缺失回退 zh，再缺回退 key 本身**；`{var}` 占位符插值；
- **切换机制**：设置页「偏好 → 界面语言」下拉（`#prefs-lang`，zh/en）→ `I18n.setLang()`：写 `localStorage('atp_lang')` + `document.documentElement.lang` 同步（zh→`zh-CN` / en→`en`）+ 派发 `atp:langchange` → app.js 重渲染 `renderNav()` + `renderView(activeView)` + `document.title`（引导中额外 `renderTourStep()`；帮助面板开着时 `renderHelp()`）；**首载**：localStorage → `navigator.language` 前缀（`zh*`→zh，否则 en）→ 默认 zh；切换即时生效无需刷新；
- **开着的东西都要跟着走（R94）**：切语言时刷新的是**用户此刻可能正开着的**每一块 —— 导航、数据表表头、当前视图、标题、引导、以及**非模态的帮助面板**。`#help-panel` 的标题与关闭按钮是 `[data-i18n]`（`applyStatic()` 换掉），四行快捷键与 `#help-context` 却是 `renderHelp()` 用 JS 建的、**没有钩子**，而它全仓唯一调用点是 `toggleHelp` 的**打开**分支 ⇒ 漏刷新就是「同一块面板两种语言」，且整会话不自愈。**门禁** `state_gate::the_language_switch_refreshes_every_overlay_it_can_show` 从两处**推导**：浮层名册取自 `ui/index.html`（`#app` 之后的顶行元素带 `hidden` 类）；模态与否取自 `ui/css/style.css` 的类规则里有没有 `inset: 0`（模态浮层的全屏遮罩挡住了设置页的语言下拉 ⇒ 用户不可能在它开着时切语言，故不入射程）；写者名册取自「函数体里同时出现该浮层的某个 id 与 `T(`」⇒ **新增浮层或新增写者忘了登记会变红**。**射程**：门禁是**词法**的 —— 它证明刷新名册覆盖了派生出来的每个非模态浮层的每个写者，**不**证明屏幕上那一刻的文案真的是当前语言（那一半归 jsdom 探针），也**看不见**「切语言时干脆把面板关掉」这种竞争修法（探针 `A4` 腿把它拒掉）。
- **`#app` 内部的卡片也要跟着走（C2178）**：上一条 R94 的刷新名册按构造只取 `ui/index.html` 里 `#app` **之后**的顶行浮层，而**行内卡片是 `#app` 的后代** —— 语言下拉只长在设置视图里、`switchView()` 又从不关卡片 ⇒ 真实路径是「打开卡片 → 走到设置 → 切语言 → 走回来」，卡片里**由 JS 写死**的那半文案就停在旧语言，且整会话不自愈（各视图的渲染函数都不碰卡片：上架卡片的下拉只在**数据源**变化时重建，两张表单的标题只在**打开**时写一次）。**修法按写点的频道分工**：能表达成属性的一律押 key 交 `applyStatic()`（`#model-form-title` / `#dept-form-title` 改成 `dataset.i18n = <key>`，与上一节 R134 的 `#share-form-card h3` 同规）；**表达不了属性**的计算型文案（带 `{n}` 插值的单价提示、Plan 提示、三个下拉的选项清单）另有一个具名重绘 `renderShareFormCopy()`，由 `atp:langchange` 处理器调一次 —— 它**就地改每个 `<option>` 的文本**而不是重建列表（重建会把用户已选的三级一起重置回第一项）。**门禁** `state_gate::the_language_switch_refreshes_the_panels_inside_the_app`：名册**派生**自 `inline_panels_inside_app`（与 C2176 共用同一处声明），三条规则全部派生 —— ① 面板内每个被「口语文案」（写点所在节点体内出现 `T(`）写过的元素，都必须存在一个**从处理器够得着、且不被 `.dataset.` 守卫拦在中间**的重写点；② 处理器碰到的面板必须**真有**要刷的口语文案（给纯属性通道的卡片补一次重绘判红）；③ 判「开没开」必须读卡片**自己的**开合频道（卡片用 `.hidden` **属性**开合 ⇒ 读 `classList` 判红，R94 在 `#help-panel` 上吃过这一口）。⚠️ **射程**：门禁是**词法**的 —— 它证明「声明上的覆盖关系（谁重写了谁、有没有守卫拦在中间）」，**不**证明屏幕上那一刻真的换了文案（那一半归仓外 jsdom 探针：18 条腿，修前树恰红在 6 条轴腿、修后树全绿，其中四条**纯属性通道**的卡片（充值 / 加额 / 行内新建 key / 最近使用）在**两棵树上都绿**，正是它排除了「整块 DOM 陈旧」）；也**看不见**「切语言时干脆把卡片关掉」这种竞争修法。同轴另修一个**常驻控件**（它不在任何卡片里）：市场厂商下拉 `#mk-provider` 的重建守卫只按**数据源**计价（`live`/`none`/`mock`），与语言无关 ⇒ 切语言后回到市场视图，守卫认定「值没变过」，下拉第一项停在旧语言；键改成 `<数据源>:<语言>`（重建本就会恢复已选，与上架卡片走就地重绘的分工相对）。
- **占位符不得由「无数据标记」填充（R87）**：`T("key", { p: x })` 里的 `x` 必须是**数据**。若某处没有这个数，**换一句不含占位符的话说**，不要把 `"—"` 这类展示标记塞进 `{p}` —— 文案里 `{p}` 常常紧接着单位（`成功率 {p}%`），标记会连同单位一起印出来（「当前可用 · 成功率 —%」）。`mkDetailHtml` 的可用性一行曾正是这个形态（`const succ = m.success == null ? "—" : m.success`）⇒ 拆成 `mk.detail.availOn`/`availOff`（不含占位符）+ `mk.detail.availOnRate`/`availOffRate`（含 `{p}`）两对键，按 `m.success == null` 选。同一约定在别处的既有写法可作样板：`app.js` 的 `admin.org.stats.used` 一行（`totalQuota ? T("…used.sub", { p: … }) : "—"`，标记落在**模板之外**）。**门禁** `i18n_pack::a_placeholder_is_never_filled_by_a_display_sentinel` 的判别式是「条件表达式或逻辑兜底的**某个整操作数本身就是字符串字面量**」——`x == null ? "—" : x` 报，而 `raw || T("common.unnamed")`、`v === "" ? T("common.unassigned") : …`、`typeof x === "number"` 这些**看着像**的写法一律放行（字面量只是比较的另一侧或调用实参，不是整操作数；宽口径实测在真语料上多报 4–5 处）。变量名先按**所在函数体**解析（`n`/`name`/`model` 全仓重名，整文件口径多报 5 处）。**射程**：门禁是**词法**的 —— 它证明「喂进占位符的那个值不是展示标记」，**不**证明屏幕上的数字对（那一半归 jsdom 探针）；也**看不见**「本该带 `{p}` 的那句被整个删掉」这种竞争修法。
- **静态文案**：`index.html` 内静态中文用 `data-i18n` / `data-i18n-ph`（placeholder）/ `data-i18n-title`（title）标记，`applyStatic()` 启动时与每次切换时批量替换；**容器含表单控件的 `<label>` 用 `<label><span data-i18n="KEY">文本</span><input…></label>` 结构**（避免 innerHTML 替换销毁控件）；
- **动态文案**：`app.js` 面向用户字符串全部走 `t('key')`；**语言敏感常量存 key 而非文案**（NAV/VIEW_TITLE/TOUR_STEPS/HELP_KEYS 存 key，渲染时 `T()` 解析；SHARE_STATUS/RAISE_STATUS 的 `text` 为函数；TX_COLUMNS 的 `title`/`options` 为函数）——保证切换语言后重渲染即时生效；
- **`ui/js/*.js` 的「声明了就得有人读」（R131）**：Rust 有 `dead_code` lint，JS 没有 ⇒ 无人引用的函数 / 常量会静默留下。不变量：`ui/js/*.js` 里的每个**顶层**声明（模块体那一级，即缩进 ≤ 2），都必须在**前端代码语料**（`ui/index.html` 标记 ＋ 四个 `ui/js/*.js`）里以**标识符边界**（ASCII 字母数字 ＋ `_` `$`）出现**至少两次**（一次是声明本身）。`DAY_LABELS`（#86 把唯一读点换成了 `T("share.day."+n)`、常量却留下）与 `nowTime()`（#94「零 mock 数据」删掉 5 个调用点）曾是这条不变量上仅有的两处违反。⚠️ **本文件（散文）与 `ui/css/style.css` 刻意不算读者**：实测把本文件算进读者，门禁对上面那两处缺陷**完全失明**（本文件恰好提到过这两个名字 ⇒ 计数从 1 变 2）；提到一个名字不是读点。**门禁** `src/js_gate.rs::every_js_declaration_has_a_reader`（名册从源码派生，另有 `the_roster_covers_every_js_file_on_disk` 保证新增 `ui/js/*.js` 不会被静默漏掉）。**射程**：门禁是**词法**的 —— 它证明「树上有第二个出现」，**不**证明那个出现是**可达的**读点（注释里、字符串里、别处的死代码里的同名 token 都能让它变绿），也不认 `let a = 1, b = 2` 的第二个名字、解构名、`window.X = …` 赋值式导出（刻意的窄口径，宁可漏报不制造假红）。
- **数字/时间本地化**：`I18n.fmtNum`（zh→`zh-CN` / en→`en-US` `toLocaleString`）；`I18n.fmtRelTime`（刚刚/N 分钟前/N 小时前/昨天 ↔ just now/N min ago/N hr ago/yesterday）；数量单位（人/个/笔/次）用 `cnt.*` 键（zh 带量词，en 纯数字）；
- **后端错误映射**：`api.js` 抛错前过 `I18n.mapErr()`——en 模式下已知中文错误映射为英文，未知**原样返回**；zh 模式原样透传；`ERR_MAP`（`i18n.js`）按**最长匹配**取值，带运行期插值的消息只登记到插值符之前的稳定前缀（写全模板永远匹配不上）。**后端每写一条用户可见的中文错误，就必须在 `ERR_MAP` 里登记**，并给两个包加对应键——否则英文界面上直接显示中文，而 `cargo test` 全绿（`src/i18n_pack.rs::every_backend_error_message_reaches_the_wordlist` 现在把这条约束变成门禁：它扫 `BACKEND_ERROR_SOURCES` 列出的后端源码，逐条断言「能被 `ERR_MAP` 命中」，并由 `backend_error_sources_cover_every_file_that_emits_an_error_literal` 用「实际发出错误字面量的文件集合」兜住漏登记的文件，另由 `every_error_key_site_has_a_readable_write_form` 兜住「值被写成裸标识符、提取器读不到」的形态——见下节；反方向的 `every_err_map_entry_matches_a_backend_message` 问的是「`ERR_MAP` 每条中文原文今天还命中得了后端文案吗」——后端删了文案而词表与语言包没跟着删，那条 row 与它的键就成了走不到的孤儿，今天已命不中的历史条目在 `src/i18n_pack.rs::LEGACY_ERR_MAP_ROWS` 日落清单上，精确相等）；**`api.js` 自己的文案一律按 key 取**（`T("err.network")` / `T("err.http", {n})` 等），文件内不写中文原文（`api_client_error_text_is_key_based`）。
- **单语原则（v1.21.1 去混排）**：zh 词典值一律纯中文（仅保留 API/Key/Plan/tokens/CSV 等专有名词、键盘快捷键与占位符），不再内联英文注释；`index.html` 已移除全部 `<span class="en">` 静态小字（55 处）；`.en` CSS 样式已删除；en 词典保持纯英文；
- 冒烟测试：node 无 DOM 桩跑 i18n.js（t/setLang/mapErr/fmtNum/fmtRelTime 断言，见开发记录）；Key 一致性扫描（`src/i18n_pack.rs` 门禁：`app.js` 的 `T()` 字面量与 `index.html` 的 `data-i18n*` 属性，**逐条断言每个被引用的键都存在于 ZH/EN**；两侧的计数由该文件的阳性对照常量（`T_LITERAL_DISTINCT` / `STATIC_ATTR_DISTINCT`）拥有，此处不复述）。
- **整包可达性（C2155）**：语言包是**双份**的，一个没人引用的键不会报错、也不会被上面两条门禁看见——它们只问「**引用了的**键在不在包里」，方向**相反**。而 C2153 证明这类**孤儿键可以是活缺陷的指纹**（`share.toggle.relisted` 两包俱在却无人可达 ⇒ 共享切换的结局少了「重新上架」那一支），C2154 把当时那 59 个逐条裁定为残留/弱项/宿主裁定（零活缺陷）。**不变量**：一个键「可达」当且仅当它以**键 token 边界**（ASCII 字母数字 ＋ `_` `.` `-`）出现在消费语料——`app.js`/`api.js`/`data.js` **剥注释**后的代码 ＋ `index.html` **剥注释**后的标记 ＋ `i18n.js` 语言包区段**之外**的代码——或以**动态前缀**（`T("share.day." + …)`；前缀集合派生自语料本身，不写名册）开头。注释里的键名**不是**消费者（#296）。
- **CI 覆盖**：`src/i18n_pack.rs::every_pack_key_reaches_a_consumer` 断言「计算出的不可达集合 == `UNREACHABLE_PACK_KEYS`」**精确相等**（不是子集）。该清单是**日落清单**不是豁免注册表：新增一个无人用的键变红、从清单删一条而键仍不可达变红、**把某条日落键接上线也变红**（必须**同时**移出清单）。判别式由 `pack_reachability_checker_detects_injected_defects` 用**合成输入**自证：边界规则（`a.b` 不得被 `a.bc` 里的子串命中，坑 #333）、动态前缀、注释不是消费者、空语料下全部不可达。**射程**：门禁钉的是**清单**，**不删键**（缩清单——可安全删的是 `dup-sibling`/`zero-mock`/`composite`/`rename` 四类——#270 `pack-key-shrink` 已落地；此后仍会有新键进入清单，长度以 `UNREACHABLE_PACK_KEYS` 为准，此处不复述）。⚠️ 动态前缀规则在**今天的真语料上是冗余的**（`share.day.1..7` 同时被 `index.html:305-311` 的周几芯片静态绑定 ⇒ 删掉 `app.js` 那段拼接，该家族仍可达、门禁照绿）；它是为**未来**的动态家族准备的，牙齿由合成输入证明。

## 仪表盘「我的共享」数据源与降级约定（v1.21.2，rant 2026-08-19T15:48:17 BUG）

- **数据源**：登录后 `loadDashboard()` 拉取 `/api/wallet` + `/api/dashboard` + **`/api/sharings`**（此前漏拉 sharings → 仪表盘「我的共享」恒显示 `D.SHARINGS` mock，如 GLM/deepseek 假行）；`Live.sharings` 拉取成功后 `renderDashboard()` 用真实数据渲染「厂商 · Plan / 已用 / 额度 / 累计收益」；
- **降级原则**：**mock 只用于游客模式**——`Live.x ? view(Live.x) : D.x` 的 fallback 在登录态一律不得暴露 mock：
  - 登录态 `Live.sharings` 为空数组（`[]`，上架 0 条）→ 空态「还没有上架的 key」；
  - 登录态拉取失败（`null`）→ `setLiveError($("#dash-sharings"), loadErrorHtml(空态文案, T("err.loadFail")), () => loadDashboard())`：空态 + 「重试」按钮（`data-live-retry` 容器级委托），不白屏、不显示 mock；
  - 游客模式（`loggedIn()` 为假）→ 继续用 `D.SHARINGS` mock 浏览（不变）；
- **覆盖范围**：仪表盘 `renderDashboard()` 与共享管理 `renderSharing()` 两处 `Live.sharings` 消费点均按此约定（共享页为登录态专属视图，原 mock fallback 只在拉取失败时暴露，同属本 bug 类）；
- **冒烟测试注意**：登录态断言「我的共享」不得含 `glm-5.2` / `deepseek-v4-flash` 行；干净库（上架 0 条）应见空态文案；stub `api.get("/api/sharings")` 抛错时断言出现 `[data-live-retry]` 按钮且点击后重新调用 `loadDashboard()`。

## 设置 / 管理 / 运营布局约定（v1.22，rant 2026-09-11T16:23:43 PR6）

- **page-head crumb**：9 个视图统一 `.crumb`（`/ 设置` `/ 管理视图` `/ 运营视图`），与仪表盘/市场/共享/钱包/交易一致；
- **管理视图**（6 tab）：成员管理 pane 增加 `#emp-search` 成员搜索（成员名 / 邮箱 / 部门，`hl()` 高亮）+ 表格「角色 / 部门 / 永久点数 / 赠送点数 / 可用」列；共享概览 pane（`data-admin-pane="sharings"`，issue #456）是两张表——「共享成员」与「共享模型」——加四张统计卡，一个 `#share-admin-search` 同时过滤两张表，数据来自 `GET /api/admin/sharings`；用量报表用 `.card-grid-3` 三栏；组织管理与模型管理的工具栏为「搜索 + `.grow` + 主按钮（`btn-sm`）」，与原型一致；
- **运营视图**（2 tab 不变）：运行概览新增四张卡片——**服务版本**（`/api/ops/runtime` 的 `version`，取自 `env!("CARGO_PKG_VERSION")`，与 `/healthz` 同源；前端**不得**写死版本号）与**运行时长**（`uptime_secs` / `uptime_days` / `uptime_hours` / `uptime_minutes` / `uptime_secs_rest`，进位在后端 `split_uptime` 完成，前端 `fmtUptime` 只挑「最高两个非零位」并取 `ops.uptime.{days,hours,minutes,seconds}` 单位）、**今日调用量（按小时）** `.bar-list`（`today_hours`，服务端 0-23 全量补零；GROUP BY 会省略无调用的小时，不补零会让柱子整体左移，与交易页 `txTrendDays` 同款坑）与**上游 key 状态** `.mini-list`（`key_health` 按厂商聚合 total/on/off，三态 pill：全部启用 / N 个停用 / 全部停用 —— C2158 改名，见下文同名小节）；成员充值的搜索框移到卡片标题行右侧（原型 `.spread`）；
- **交易量卡（回归修复）**：`total_txs`（`ops.stats.trades` + `cnt.trades` + `ops.stats.trades.sub`）自 `85982e8`（PR #80）起就在 `/api/ops/runtime` 返回（口径见 `src/routes/ops.rs`：读模型 `tx_facts` 的 `SUM(row_count)` 即账本条数，累计**全部类型**），但 v1.22 零 mock 重构 `89963f3` 删掉 mock 分支那张卡时漏了重接。**这不是原型对齐**——原型没有这张卡（原型 4 张，实现 9 张，多出的卡是刻意的）。值一律取自响应，**不取** `D.TRANSACTIONS`；
- **零 mock 不破**：以上数据全部来自真实端点，加载失败仍走空态 + 重试（`.mini-item` / `.bar-row` 只在有真实数据时才渲染）。

## 交易类型筛选：一份状态，两套控件（C2112）

- **只有一份状态**：交易页的「类型」筛选器有两个控件 —— 顶部 **`#tx-tabs`**（全部 / 消费 / 收益）与「类型」列表头下的 **`select.th-filter[data-filter-key="type"]`**（6 个库内值）。**状态只存在 `txTable.filters.type`**（空串 = 不限；取值恒为库内值 ⇒ 语言无关，见 C2031：「选项 value 与文案分离」）。
- **两者都读写它**：`txTypeFilter()` 是唯一取值定义（`loadTransactions` 的 `type` 参数、`renderTransactions` 的 tab 高亮都调它）；`setTxTypeFilter(v)` 是唯一写入口，并**同步已渲染的 select**（#148 之后表头不重建 → 控件值不会自己跟上状态）。
- **删掉的第二份状态**：`txTab`。此前顶部 tab 另存一份 `txTab`，而请求按 `filters.type || txTab` 取值 ⇒ 列筛选一旦出值，tab 的写入就被永久盖住：点 tab 只是挪高亮、列表不变（**死控件**），高亮却仍按 `txTab` 画（**说谎的指示器**）。jsdom 实测（改前 5/11）：列筛选选「赠送」后，请求 `type=gift` 而「全部」仍高亮；点「消费」后请求仍是 `gift`、`select` 仍显示 `gift` 而高亮已跳到「消费」——三者各说各话。
- **高亮口径**：生效值不属于 all/consume/earn 时（topup / withdraw / gift / expire）**没有任何 tab 自称生效**（都不高亮），因为把「全部」点亮而列表只有赠送行同样是说谎。改版后不变量：**请求参数 / tab 高亮 / 列筛选 select 三者恒为同一份状态的投影**。
- **冒烟测试注意**：点 tab 后状态已变，重拉由 `renderTransactions` 的筛选签名比对触发 —— **不要再显式 `loadTransactions()`**（会与它并发两次请求，后到者可能把先到者的行覆盖回去）。断言请比对「最近一次 `/api/transactions` 请求的 `type`」与「高亮的 tab」与「`select` 的 value」，三者用**同一个派生**（`wantTabs(type)`），不要写死字面量 —— 字面量会在应用的高亮恰好拼对时误绿。

## 交易表「模型」/「Key」列：单元格文案 = 筛选口径（C2113）

- **两列都是服务端筛选**：`txFilterParams()` 把「模型」列的文字发成 `model`、「Key」列发成 `key_name`，服务端 `tx_where` 用 LIKE 匹配库内值（`transactions.model` / `api_keys.name` → `key_label` 表达式）。**客户端 `filterRows` 只用于导出 CSV**（过滤当前页），表格本身的行由服务端全量过滤 + 分页。
- **不变量**：**单元格里出现的每一段文字，都必须能被该列筛选命中**。因此无值行只能用**语言中性的占位符 `—`**（`user` 列与 Key 列消费分支早已如此），**不能**填本地化类型名 —— 服务端没有语言包，`txType(t.type)`（「赠送」「过期」）在 SQL 里永远匹配不到，按它筛选得 0 行（C2113 修前即此：文案看似可筛选，实际是**说谎的漏斗**）。
- **两侧逐字对应**：`txsToView` 的 `t.model || "—"` / `t.key_name || t.key_label || "—"` ↔ `tx_where` 的 `COALESCE(NULLIF(…, ''), '—')`（Key 列是 `COALESCE(NULLIF(ak.name,''), NULLIF(<key_label 表达式>,''), '—')`，逐层 `NULLIF` 才能对齐 JS `||` 把空串当缺失的语义）。
- **改文案就要同时改两侧**：这是「显示口径 = 筛选口径」类的第 4 处（前 3 处：点数有符号值 C2054、时间列 C2111、Key 列空名兜底 C2101）。`tx_model_and_key_filters_match_the_displayed_placeholder`（`src/routes/wallet.rs`）钉住服务端半边（本条自 `dfa7318` / #231 起把名字多写了一个 `transactions_` 前缀，那个名字从未存在过）；阴性对照断言「类型名不再是模型列的可筛值」，防止有人反向把中文标签硬编码进 SQL。
- **冒烟测试注意**：前端半边（单元格文本）用 jsdom 启真 `index.html` + 四脚本、stub `fetch` 喂各类行（consume / gift / topup 哨兵）后**读渲染文本**；服务端半边由 Rust 测试覆盖。两侧的期望值都要**从同一条规则推出**（「库内值，空则 `—`」），不要照抄另一侧的输出 —— 照抄会让两边一起错。

## 会话恢复：非 401 失败不得演成「已登出」（C2124）

- **唯一入口**：boot 的会话恢复（`app.js` `DOMContentLoaded` 里那个 IIFE）只做一件事 —— `if (api.getToken()) await restoreSession();`。判定与降级**全部**写在 `restoreSession()` 里，登录页不再自己接错误。
- **三档判定，只有 401 能判「未登录」**：401 = token 已被服务端作废（`api.js` 已清 token + `__atpLogout` 回登录页），**不重试**（重试不会让失效 token 变有效）；网络错误（`status === 0`）/ 5xx（含网关 504）视为**可重试**，等 1 s 重试**一次**（抖动通常只持续数百毫秒）；其余 4xx 不重试（重试无意义）。
- **不变量**：**`api.getToken()` 非空时，任何非 401 失败都不得把用户摆在登录页**。重试后仍失败 ⇒ **照常 `enterApp()`** 并 `toast(T("login.session.fail"))`。理由：token 仍在却显示登录页 = 谎报「已登出」，而 URL hash 还指向上次视图，用户只会理解为被踢出（宿主 2026-09-14 21:00 实测：`/api/me` 被拖到网关 504 时「停在登录页 + token 仍在 + hash 仍是 `#/sharing`」三特征同现）。
- **两个状态分开表达**：「加载失败」由各视图自己的降级态（`loadErrorHtml` / `loadErrorRow` + 重试，见「登录态零 mock 约定」）承担；「未登录」只由 401 路径承担。若 token 其实已失效，进入 app 后第一次真实请求会拿到 401，由 `api.js` 清 token 回登录页 —— 那条路径给出的才是诚实的「登录已过期」。**不要**为了「稳妥」把非 401 也当作登出。
- **文案**：`login.session.fail` 只说「加载失败」，**不得**写成「请重新登录」（会与 `login.session.expired` 混为一谈）。这条由 `src/i18n_pack.rs::session_failure_copy_does_not_claim_the_user_is_logged_out` 在 CI 里钉住（两档文案必须不同 + 失败档不得要求重新登录）；**视图那一半（非 401 必须进 app）是 JS 控制流，CI 里没有 JS 测试运行器**，只能靠本节约定与下面的冒烟测试。
- **冒烟测试注意**：用 jsdom 启真 `index.html` + 四脚本、只 stub `fetch`，按 leg 脚本化 `/api/me` 的响应：`200` → app 可见 + 登录页隐藏 + `/api/me` **恰好 1 次**；`504` 或 fetch reject → app 可见 + 登录页隐藏 + token 仍在 + toast 是 `login.session.fail`；`504 → 200` → 恰好 **2 次**调用且无错误 toast；`401` → 登录页可见 + token 清空 + **恰好 1 次**（不重试）；无 token → `/api/me` **0 次**。断言期望值一律 `T("login.session.fail")` 现取，**不要**在测试里写死文案字面量。

## 401 的语义由调用方声明：凭据端点不是「会话过期」（C2120）

- **咽喉的默认行为**：`api.js` 的 `request()` 见到 401 就做全局登出（`clearToken()` + `window.__atpLogout()` → 回登录页 + `toast(T("login.session.expired"))`），并抛 `{status: 401}`。这对**业务端点**是对的：401 只能是我们带上去的会话凭据被服务端否掉了。
- **但有两个端点故意用 401 表示「你刚提交的凭据不对」**：`POST /api/auth/login`（邮箱不存在 / 口令错）与 `POST /api/auth/change-password`（旧密码错）。后者的两个 401 目前**没有前端消费者**（全仓 `ui/` 无该路径调用点），只作为规则的一部分记录在此。
- **声明方式**：`api.post(path, body, { on401: api.CREDENTIAL_401 })`。`api.CREDENTIAL_401` 是 `api.js` 导出的唯一取值；**不声明（或声明未知值）一律按会话失效**——漏声明只会「多登出一次」，不会「少登出一次」，失败方向是安全的。
- **不变量**：**凭据端点的 401 不得清 token、不得回登录页、不得弹 `login.session.expired`**。它按**普通错误**抛给调用方（保留 `status === 401`），由该表单自己的行内错误呈现 —— 登录页是 `setFieldError($("#login-pass"), T("login.err.bad"))`。
- **修前实测**（jsdom 启真 `index.html` + 四脚本、只 stub `fetch`、驱动**真表单**、后端回 401）：行内「邮箱或密码错误」与「登录已过期，请重新登录」**同时**出现在屏幕上 —— 后者把一句「你从未登录过」念给了刚输错密码的人。两层都跑（`handleUnauthorized()` 先截胡，异常随后冒泡到 `catch`），错的是前一层。
- **折入的同轴缺陷**：登录成功后不再 `await loadSession(); enterApp();`，而是走 boot 的**同一个**入口 `restoreSession()`（`if (await restoreSession()) toast(login.welcome)`）。理由与「会话恢复」小节完全相同：**token 已存却停在登录页 = 谎报「已登出」**（改前 `saveToken()` 之后 `loadSession()` 一旦非 401 失败，token 留在 storage 里而人留在登录页）。凭据已被接受之后，401 就不再是「登录失败」了。
- **CI 覆盖**：形状（调用点声明了 + 咽喉的 401 分支受该声明守卫 + 全局登出没被整段删掉）由 `src/i18n_pack.rs::credential_401_is_not_a_session_expiry` 钉住；控制流本身没有 JS 运行器，与上节同理。
- **冒烟测试注意**：① stub `POST /api/auth/login` → 401，主断言是 **toasts 不含** `T("login.session.expired")`（改前为红，有鉴别力），行内错误 **等于** `T("login.err.bad")` 只能作阳性对照（改前已绿）；② 另起一条 leg：带 token boot + stub `GET /api/me` → 401，断言 token 被清 + 回登录页 + toasts **含** `login.session.expired` —— 这条防止有人用「干脆不做全局登出」来让 ① 变绿；③ 再一条：登录成功但 `/api/me` 回 500，断言 app 可见（与「非 401 不得停在登录页」同一条不变量）。

## 时间戳：一律整串交给时间 helper（C2126）

- **唯一的线上格式**：后端用 `dao::utc_iso()` 统一序列化，前端拿到的一律是 `YYYY-MM-DDTHH:MM:SSZ`（`src/dao.rs` 的 `format!("{date}T{time}Z")` 是这条契约的载体）。前端**有**一族现成的本地化 helper：`fmtPrecise`（本地精确到秒）、`timeCell`（单元格：主文本 + 悬停）、`timeAgo`（相对时间）、`localMD`（本地月-日）、`utcMonth`（UTC 月键）。
- **不变量**：**时间戳必须以原始串到达渲染器，格式化只能由 helper 做**。不允许在中间层用 `.slice()` / `.replace()` 自己加工一个线上时间戳 —— 加工 helper 的**输出**可以（`fmtPrecise(k.created_at).slice(0, 10)` 取本地日期就是对的），加工**线上串**不行。理由：那个串是 UTC 且带 `T`，自己切会同时犯两个错 —— 泄出 ISO 的 `T`（屏幕上真的出现 `09-13T16:30`）并按 UTC 显示。要截断/换格式，就加在 helper 之后。
- **修前三处**（都在 `ui/js/app.js`，同一把尺子）：① 管理员加额申请「已处理」行 `(r.created_at || "").slice(5, 16)` → 屏幕上是 `09-13T16:30`；② 设置页 API Key「创建时间」`String(k.created_at || "").slice(0, 10)` → UTC 日，东八区用户在当地 08:00 前看到「昨天」；③ 交易视图行 `time: (t.time || "").replace("T", " ").slice(0, 16)` → **在渲染器之前**就把秒抹掉，而列（`timeCell(t.time, true)`）与 CSV 导出的口径都是 `HH:MM:SS` ⇒ 屏幕上的秒永远是伪造的 `00`（C2111 统一了「导出 = 单元格」，两份口径同源之后，源头的截断就成了口径本身）。
- **改法**：① `timeCell(r.created_at, true)`；② `fmtPrecise(k.created_at).slice(0, 10)`；③ 视图行原样 `time: t.time || ""`。**零新增 i18n 键**（helper 只做数值格式化，文案键与本次无关）。
- **CI 覆盖**：`src/i18n_pack.rs::wire_timestamps_reach_the_renderer_unsliced` 钉两件事 —— `_at` / `last_used` 这类线上字段不得被 `.slice()` / `.replace()` 原地加工（含阴性对照：提取器必须认得出修前的两种形态、并放过 `fmtPrecise(...).slice(...)` 与纯透传 `last: k.last_used || null`），以及 `txsToView` 返回的视图行里 `time` 必须是裸值。
- **冒烟测试注意**：jsdom 启真 `index.html` + 四脚本、只 stub `fetch`，夹具必须带**非零秒**（`2026-09-13T16:30:45Z`）—— 用 `:00` 的夹具看不见第 ③ 面（改前改后都是 `:00`）。三面的期望值都从夹具用 `Date` **独立算出**（本地时间/本地日期），不要抄 helper 的输出。**时区是前提而不是细节**：`TZ=UTC` 下本地 == UTC，本轴整体不可见，探针必须先断言时区。

## 行内卡片的 Enter 提交：容器级委托，不逐字段登记（C2127）

- **两类容器，两条路**：`#share-form` 是**真 `<form>`**（配合 `type="submit"` 按钮，浏览器自己实现隐式提交，所有字段免费获得 Enter）；其余行内卡片是 `<div class="form">` / `<span class="inline-edit">`（`#topup-card` / `#raise-card` / `#dept-form-card` / `#model-form-card` / `#ak-new-inline`），隐式提交不存在，得自己实现。
- **不变量**：**Enter 提交挂在容器上（`wireEnterSubmit($("#某卡片"), "#某确认按钮")`），不得逐字段登记**。逐字段 `$("#某字段").addEventListener("keydown", …)` 等于把「哪些控件能提交」抄成一份**名册**，而名册不会随控件增长 —— 模型表单曾有 10 个可输入控件、只登记了 2 个（厂商 / 模型名），输入价 / 缓存命中价 / 输出价 / 高峰三价 / 上下文窗口 / 最大输出这 8 个按 Enter 毫无反应（点「确认」都能提交）；而同页的部门表单每个字段都登记了（2/2）⇒ 是漏登记，不是取舍。
- **哪类控件算「提交」**：只有文本类输入控件（`NON_TEXT_INPUT_TYPES` = checkbox / radio / button / submit / reset / file / range / color / hidden 之外）。这与真 `<form>` 的隐式提交一致；焦点在「取消」上按 Enter 更不该提交（这正是委托到容器时要早退 `button` 的原因）。
- **请求只走一处**：委托只 `btn.click()`，不自己复制一遍校验与请求 —— 忙碌态（`withLoading`）、字段校验、API 调用都留在确认按钮自己的监听器里。
- **CI 覆盖**：`src/i18n_pack.rs::enter_submit_is_delegated_to_the_card` 钉形状 —— ① 任何让 Enter 去点确认按钮的 `keydown` 登记都不得挂在 `ui/index.html` 里声明于 `input` / `select` / `textarea` 的 id 上（阳性对照：`#chat-input` 的 Enter 是「发送消息」不是「提交表单」，不点按钮 ⇒ 不得被误判）；② `wireEnterSubmit` 必须在容器参数上登记、早退非 `INPUT` 与非文本类型；③ 五张卡片都必须走这个 helper，且 helper 调用数与卡片数相等。
- **冒烟测试注意**：每个控件跑**同一件事两遍** —— 在控件里按 Enter vs 用**相同的字段值**点确认按钮，比较是否发出了同一个请求（点确认那一遍是控件**自带的阳性对照**，排除「这个表单本来就用这些值提交不了」）。⚠️ `withLoading` 会把提交推迟 **320ms**，等待须 > 320ms，且每条腿前清空请求记录，否则会读到上一条腿的请求（结论完全反向）。

## 市场行的「可用性」只有一个事实：`avail`（C2128）

- **一个事实，四处渲染**：一个市场行的可用性由 `avail` 表达 —— 厂商单元格的绿点（`.dot`）、「使用」按钮的 `disabled`、可用性筛选下拉（「仅可用」）、展开详情里的「当前可用 / 当前繁忙」四处都读它。`keys`（key 计数）**不是**第二个事实，它只是**有计数时才存在**的补充说明：登录态由 `modelsToView()` 从 `/api/models` 的 `available_keys` 填，游客兜底表（`data.js > MARKET`）按 rant 2026-08-19T15:54:06「虚构数据已移除」**不携带**任何计数（同源被删的还有 `multi` / `success`）。
- **不变量**：**没有计数时不得把它读成「无 key」** —— 可用性 pill 必须先看计数（≥2 多 key / ==1 紧张），没有计数时回落到 `m.avail`（可用 / 无 key）。违反的后果是同一行自相矛盾：C2128 实测（jsdom 真 `index.html` + 四脚本）游客市场 **7/7 行**的这一格都渲染成「无 key」，而其中 **6 行**的圆点是绿的、「使用」按钮可点。
- **修法**：`availPill(m)` 增加一个**由 `m.avail` 驱动**的回落档（新键 `mk.avail.on`，zh「可用」/ en「Available」）。**不给兜底表补手写计数** —— 那等于把虚构的运营数据展示给游客，正是 v1.22 清理掉 `multi`/`success` 的那件事；游客要看到真实计数，就得让数据来自 `/api/models`。
- **CI 覆盖**：`src/catalog_gate.rs::market_availability_pill_agrees_with_the_row_it_renders` 钉两半 —— ① **消费侧**：`availPill` 体内必须出现 `m.avail`（阳性对照：兜底表每一行都必须有布尔 `avail`，同时证明这个字段名不是拼错的）；② **数据侧**：`MARKET` 行不得出现手写的 `keys`（挡住「给兜底表补计数」这条错修法）；③ 「使用」按钮所在行也必须读 `m.avail`（pill 要与它同源）。`js_function_body_stops_at_the_right_place` 再自证提取器不吞下一个函数，并用**合成输入**（删掉回落分支）证明断言有牙齿。
- **冒烟测试注意**：本轴只在**游客腿**可见（登录态 `keys` 恒存在，三档计数 pill 正常）⇒ 探针必须两条腿都跑，并把登录腿当作**阳性对照**（`keys=3/1/0` 必须渲染成三档），否则「pill 只会渲染一档」与「游客数据缺字段」两种解读都被拒不了。游客腿的行数（7）、圆点、按钮禁用态都要读**渲染后的 DOM**，不要读 `MARKET` 字面量。

## 视图载荷缓存：一个槽一个写者，且写者自己记下有效性证据（C2131）

- **`Live` 是「某个视图自己的载荷」的槽表**：`Live.transactions` 是**交易视图自己的**载荷（`loadTransactions` 写），`Live.apiKeys` / `Live.adminModels` / `Live.departments` / `Live.sharings` 同理。槽是缓存，缓存**必须**能回答「里面这份数据还算不算数」。
- **证据与载荷同源**：交易槽的有效性证据是 `txTable.loadedPage / loadedPageSize / loadedFilterSig`，由 `loadTransactions` 在写槽的**同一个函数**里写下；`renderTransactions` 的守卫只比这三项，不一致就重拉。因此**写槽的人必须就是写证据的人** —— 换了写者而证据不跟着搬，守卫比的就是**另一个写者的账本**，缓存内容与守卫手上的证据脱钩。
- **不变量**：**一个槽只能有一个写者**（`writes(Live.transactions) == {loadTransactions}`，且等于写 `txTable.loaded*` 的函数集合）。仪表盘要一个「交易笔数」数字时，它发的是**另一种查询**（`/api/transactions?page=1&page_size=1`，不带时间范围，只为读 `total`）—— 这类载荷只能进自己的槽（`Live.tradeCount`），**不得**住进交易视图的缓存。
- **修前实测**（jsdom 启真 `index.html` + 四脚本、只 stub `fetch`、冻结交易视图自己的请求以固定中间态）：`loadDashboard` 把那个 1 行载荷写进 `Live.transactions`，而守卫只比 `txTable.loaded*`（仪表盘一项都不碰）⇒ **放行外来载荷**。再入交易页（`renderView` 先同步 `renderTransactions()` 再异步拉取）三张脸同时说谎：表格 **1 行**（`page_size=1`）、汇总卡挂着「当前筛选」却显示**全时段**聚合（那次请求不带范围）、趋势卡「**趋势数据加载失败**」（`trend` 只有 `loadTransactions` 会挂上，而它既没发也没失败）。首次进入交易页不触发（`txTable.loadedPage` 仍是 `undefined` ⇒ 守卫为真 ⇒ 走重拉直接返回）。
- **为什么这条必须由静态门禁钉，而不是由 DOM 探针钉**：竞争修法「扩守卫」（让守卫也比对载荷的 `page_size`）能让探针的**全部缺陷断言**（B1/B2/B3）变绿 —— 探针只能证明「屏幕上不再是外来载荷」，证明不了「槽里不再是外来载荷」。而 `exportTxCsv` 直接读 `Live.transactions.items`、**不经那道守卫**，槽被污染它照样导出外来的那 1 行。A/B 实测：改前树门禁红、探针红 `{B1,B2,B3}`；扩守卫腿门禁**仍红**、探针轴断言**全绿** ⇒ 方向由门禁钉。
- **CI 覆盖**：`src/state_gate.rs` 钉两件事 —— ① 交易槽的写者名册**恰好**是 `{loadTransactions}`；② 写槽者集合 **==** 写 `txTable.loaded*` 者集合（两者都不为空，空集上的集合断言会假绿）。另有仪表盘那条：必须**仍拉**那个只取 `total` 的查询、必须写/读自己的 `Live.tradeCount`、**不得**读写交易槽（否则「把请求整段删掉」这种「修法」会让断言变绿而笔数永远是 0）。`the_body_extractor_stops_at_the_right_place` 自证函数体提取器不吞下一个函数，`the_scanners_have_teeth_on_a_second_writer` 用**合成输入**证明判别式有牙齿（含阴性对照：`if (Live.transactions)` / `Live.transactions.items` / `=== null` / 守卫里的 `txTable.loadedPage !== …` 都**不是**写）。
- **冒烟测试注意**：夹具必须让两种查询口径**真的不同**（带范围 vs 不带范围的 `summary` / `total`），否则「渲染了外来载荷」与「正常状态」在屏幕上无法区分。冻结交易视图自己的请求以固定中间态，并另起一条**阳性对照腿**（同样冻结、但把「先去仪表盘」换成「先去市场」）—— 红必须由那次仪表盘访问造成。射程：门禁只认**字面**的 `Live.<槽>` 与 `liveLoad("<槽>"`；动态键（`Live["transactions"] = …`）看不见。

## 按会话缓存的生命周期：身份边界必须清空，且每个视图都要有自己的 loader（C2132）

- **`Live` 是按会话的缓存**（上节讲它的写者），所以它的**生命周期**与「谁登录了」绑定。两条不变量：
  1. **身份边界必须丢弃每一个槽**。会话建立（`loadSession`：boot / 登录，两者都经 `restoreSession`）与会话结束（`exitGuest`：登出 / 401）两侧都要清空。清空必须**派生自** `Live` 的对象字面量（`Object.keys(Live).forEach((k) => { Live[k] = null; })`）—— 手抄名册会在新增槽时静默漏掉。
  2. **`renderView` 的每个分支都必须「既渲染又拉取」**。它是唯一允许「先同步渲染缓存、再异步拉取」的地方，于是「只渲染不拉取」的分支就是**永远显示缓存**的分支。
  3. **边界要收拾的不只是 `#app`**（C2171）。`#app` 之外的浮层（帮助面板 / 聊天弹窗 / 首启引导）是它的**兄弟节点** ⇒ `$("#app").classList.add("hidden")` **不会**连带隐藏它们。`exitGuest()` 因此还要调 `resetSessionOverlays()`，把每个浮层交回它自己的关闭器（`toggleHelp(false)` / `closeChat()` / `closeTour()`）。元素集合由 `state_gate::the_identity_boundary_closes_the_panels_outside_the_app` 与 `ui/index.html` **派生比对**（`#app` 起始行之后的**顶行**元素、其 `class` 含独立 token `hidden`），**零豁免清单**。⚠️ **射程**：门禁是**词法**的 —— 它证明「每个派生元素各有一个宣称要隐藏它的关闭器落在边界的调用闭包内」，**不**证明运行期屏幕上真的隐藏了（那是仓外仪器的射程，仓内 CI 无 JS 运行器）；已知盲区＝只认顶行（列 0）元素、只认字面量 `"#<id>"`、`classList.toggle("hidden", false)` 这种带第二布尔实参的隐藏不在判别式内。
  4. **边界清的不只是槽**（C2170）。`Live` 之外还有**模块级**的会话状态：交易视图的 `txTable`（`sort` / `filters` / `page` / `pageSize`）与 `txRange` / `txCustomStart` / `txCustomEnd` 都是模块级的，其中 `txTable.loadedPage` / `loadedPageSize` / `loadedQuerySig` 是载荷的**有效性证据** —— 证据属于载荷：载荷被清空而证据留下，守卫（`txQuerySig()` 比对）就会认一份**不存在**的载荷为「已加载」，下一位用户的首帧因此是**空表**（服务端按 `offset=(page-1)*page_size` 返回 `items: []`，而 `total` 照旧非零）且**不自愈**。`resetSessionCaches()` 因此还要调 `resetTxView()`，复位到**声明处的默认值**（含 `txTable.pageSize = 10` —— 清成 `undefined` 会让 `Math.max(1, txTable.pageSize || 10)` 的兜底把每页退化到 1 行）。名字集合由 `state_gate::the_identity_boundary_resets_the_transaction_view_state` **派生**（`txTable` 字面量的字段 + `txTable.loaded*` + `txQuerySig()` 读到的模块级 `let`），**零手抄名册**；证据的写者只允许装载器与边界闭包——否则在 `renderTransactions()` 里清会把守卫每次渲染都重新武装成**请求风暴**（C2146 同形）。
  5. **`#app` 内部展开着的卡片也要收起**（C2176）。上一条 C2171 收的是 `#app` 的**兄弟**浮层；C2176 收的是它的**后代** —— 行内卡片（上架表单 / 充值 / 加额 / 行内新建 key / 部门 / 模型）是「随页面 boot 收起、由用户展开」的，而 `el.hidden` 是活的 DOM 属性 ⇒ 隐藏 `#app` 不会连带收起它们；登出**不重载页面**、`enterApp()` 又按 `location.hash` 还原视图 ⇒ 下一位登录者落回上一位的视图、看着上一位半填的卡片开着，且**不自愈**（各视图的渲染函数都不碰卡片）。`exitGuest()` 因此还调 `resetSessionPanels()`，用**属性** `hidden = true`（与各卡片的开合同频道：只加 `classList.add("hidden")` 会让 `.hidden` 仍是 `false`、卡片**此后再也打不开**）把每个卡片收回去。元素集合由 `state_gate::the_identity_boundary_closes_the_panels_inside_the_app` 与 `ui/index.html` **派生比对**（`#app` 起始行之后、第一个**列 0** 行之前、**具名**、且**裸 `hidden` 属性**的缩进行），**零豁免清单**。⚠️ **射程**：门禁是**词法**的 —— 它证明「每个派生元素各有一处按属性频道指名收起它的写点落在边界的调用闭包内」，**不**证明运行期屏幕上真的隐藏了（那是仓外 jsdom 仪器的射程，仓内 CI 无 JS 运行器）；已知盲区＝只认字面量 `"#<id>"`（别名如 `shareFormCard()` 收不到）、只认具名元素（无名元素与各输入框里的**残留文本**不在本轴）。
  6. **状态复位了，它的控件投影也要跟着走**（C2180）。第 4 条复位了交易视图的模块级状态（`txRange` / `txCustomStart` / `txCustomEnd`），而**驱动请求的是状态、屏幕上用户读的是控件** —— `#tx-range`（下拉）与 `#tx-range-start` / `#tx-range-end`（两个 datetime 输入）是同一个事实的**第二个载体**。C2170 此前只认 state、C2177 又把 `#tx-range` 判为「轴外」推给它 ⇒ 控件在两轴之间**无人认领**（「『不属于本轴』的排除清单是一句无人验证的覆盖断言」）。登出**不重载页面** ⇒ 下一位登录者落回交易视图时，下拉仍印着上一位的时间窗而 `#tx-count` 按复位后的 24h 取数（**控件在说谎**）；上一位选过「自定义」时，那两个输入**既可见又带他的日期**，且不自愈（没有任何渲染路径碰这枚静态控件）。修＝控件的投影只有**一处声明** `syncTxRangeControls()`（由状态写 `.value`、按 `custom` 写可见性），`resetTxView()` 复位完状态调它一次。**门禁** `state_gate::the_identity_boundary_resets_the_transaction_view_state` 的**规则 4**：控件名册由 `ui/index.html` **派生**（`id` 以 `tx-range` 开头）、窗口状态名由 `txQuerySig()` 的读点**派生** ⇒「每个控件从某个状态投影、且每个状态都有控件」是一次**双射**判定（写字符串字面量算没投影 —— 那是默认值的第二份拷贝）。C2177 的排除清单里那一句**宣称**也顺手被验证：被排除的 `#tx-range` 必须真的落在本轴的名册里。⚠️ **射程**：门禁是**词法**的 —— 它证明「控件是从状态投影的、且落在边界的调用闭包内」，**不**证明屏幕上那一刻的值对（那一半归仓外 jsdom 探针）。
  7. **登录视图的表单也要交回默认值**（C2181）。前六条收拾的都是登录**之后**的东西；登录视图的**四张表单**（登录 / 注册 / 邮箱验证 / 找回密码）同样是这个会话留下的 —— `exitGuest()` 会把 `#login-view` 重新露出来，而登录框里的**邮箱与口令**没人清：`#login-pass` 全仓**只被读**（`const pass = $("#login-pass").value`），`#login-email` 的唯一写点是把注册流程验过的邮箱交回登录表单。登出**不重载页面** ⇒ 上一位敲下的凭据原样留在 DOM 里，下一位在这台浏览器上**只按一下「进入平台」就以他的身份登录**（无需知道密码），且不自愈。它是全站**唯一没有「打开路径复位」**的表单：上架表单由 `showShareForm()` 整表 `reset()`、模型 / 部门表单由 `open*Form()` 填（R139 那条「每张表单都必须在其**回收路径**上交回声明的默认值」的约定），而 `showAuthForm()` 只切四个表单的 `hidden` ⇒ 登录表单的回收路径**就是身份边界**。`exitGuest()` 因此还调 `resetAuthForms()`，把每枚自由文本输入写回**它声明的默认值**（`value` 属性，缺省空串）。名册由 `state_gate::the_identity_boundary_returns_the_auth_forms_to_their_defaults` 与 `ui/index.html` **派生比对**（`#login-view` 之内、`type` 为 `text` / `email` / `password` 的 `<input>`）；**刻意排除 `#login-remember`** —— 它是**设备偏好**（boot 时从 `atp-remember` 还原），清它会造出「本地存着 1、屏幕显示未勾」的第二口径；这句排除**被主测试验证掉**（元素确实存在且有还原点），不再是一句无人验证的宣称（坑 #812）。同一次还把 C2177 把 `#login-email` 判为「轴外」的那句宣称验掉。⚠️ **射程**：门禁是**词法**的 —— 它证明「名册派生自 markup、且每枚都在边界的调用闭包内写回声明默认值」，**不**证明运行期屏幕上那一刻字段真的空了（那是仓外 jsdom 探针的射程，仓内 CI 无 JS 运行器）；已知盲区＝只认字面选择器写点、只清 `value`。
  8. **表单交回的不只是「值」，还有它身上的错误装饰**（C2183）。上一条把登录视图表单的**值**交回声明默认值，而同一个字段上还挂着**行内错误**：`setFieldError()` 会给字段加 `input-error` 类、并 `insertAdjacentElement` 注入一枚兄弟 `.field-error` span；表单级横幅（`#reg-error` / `#verify-error` / `#forgot-error`，由各自 submit 里的 `showErr()` 置 `hidden = false`）又是**第三个**元素。全站其它每一张表单都在自己的回收路径上清它（`openTopup` / `openRaise` / `openModelForm` / `openDeptForm` / `showShareForm` 都调 `clearFieldError`），登录视图的回收路径就是身份边界。不清的话：上一位在注册页用一个已注册邮箱撞出「该邮箱已注册」的红框与那句话，登出后**值清了、红框与那句话留着** —— 下一位看到一个**空**邮箱框上写着「该邮箱已注册」，横幅还印着上一位那条服务端错误，且不自愈（只有用户自己去改那个字段才会清）。`resetAuthForms()` 因此先 `clearFieldError(...)` 每枚能带错误的字段、再按**属性频道** `hidden` 收起三枚横幅（不是 `.hidden` 类 —— `showErr()` 写的就是属性）。名册**两侧都派生**：字段 côté 从 `app.js` 的 `setFieldError($("#id"), …)` **调用点**取（声明位与裸标识符实参都不算，坑 #818）、再用 `ui/index.html` 的 `#login-view` 区块过滤；横幅 côté 从 markup 里 `class="field-error"` 且带 `hidden` 的具名元素取（注入的 span 是运行期建的，不在 markup 里）。`state_gate::the_identity_boundary_clears_the_auth_forms_error_decoration` 三份名单互相钉住：字段名册 ⊆ C2181 那份自由文本输入名册（且**真子集** —— `#reg-name` / `#verify-email` 从不带头错误）。⚠️ **射程**：同样是**词法**的 —— 证「每个载体都有一个写点」，**不**证屏幕上那一刻真的干净（仓外 jsdom 探针的射程）。
- **修前的两张脸**（jsdom 启真 `index.html` + 四脚本、只 stub `fetch`，驱动真导航 / 真登出 / 真登录表单）：甲用完仪表盘登出、乙登录后打开钱包 —— `#wallet-forever`（「永久点数」）显示的是**甲的** `Live.wallet.balance`（实测 `4,242.42424`，乙应为 `7.5`），**且永不自愈**：`renderView("wallet")` 当时是八个分支里**唯一**只 `renderWallet()` 的，缓存不被清就再也没人刷新它。同一根因的**瞬态**脸：乙落在仪表盘时，`renderView` 先**同步**用甲的缓存渲染 `#dash-stats`（冻结乙自己的 `/api/wallet` 即可读到：本月用量是甲的 `12,345.6789`）。
- **改法两半，缺一留红**：① `resetSessionCaches()`（派生式）在 `exitGuest()` 与 `loadSession()` 开头各调一次；② 钱包分支补上自己的 loader `loadWallet()`（镜像 `loadDashboard` 的尾段：`refreshWallet()` → `renderWallet()`）。② 顺带修掉**单会话**下的口径错 —— 此前登录后直接进钱包，`Live.wallet` 永远是 `null`，单元格只能回落到 `D.USER.balance`（= `available` = 永久 + 当日赠送）冒充「永久」。
- **CI 覆盖**：`src/state_gate.rs` 再加两条 —— `the_identity_boundaries_drop_every_session_cache`（清空必须含 `Object.keys(Live)`；体内**不得**出现逐个槽的赋值，否则就是第二份名册；`loadSession` 与 `exitGuest` 都必须调用它）与 `the_view_router_renders_and_loads_in_every_branch`（`renderView` 每个分支行都既含 `render` 又含 `load`）。两条都带**提取器自证**与**合成输入**（手抄名册 / 缺 loader 的分支必须变红）。
- **冒烟测试注意**：① 夹具必须让两个账号的钱包**可区分**，且 **`available ≠ balance`**（有当日赠送）—— 否则「拿到了自己的永久余额」与「回落到 available」不可区分；② 冻结点要**精确**：`loadSession` 自己的 `/api/wallet` 必须放行（否则会话建立就卡住），只扣住**仪表盘刷新**那一次（按序放行第 1 个、冻结第 2 个）；③ 隔离瞬态脸时，乙的**落点**必须是仪表盘 —— 若乙落在钱包，钱包的新 loader 会在登录过程中就把共享的 `Live.wallet` 刷新掉，瞬态脸**看不见**（这正是「只加 loader 不清缓存」这条竞争修法能让探针全绿的原因）；④ 断言按**读到的 DOM 文本**，不要读 `Live` 内部（探针可临时注入 `window.__Live = Live` 仅用于**诊断**）。

## 渲染谁就装载谁：一个视图可能渲染**别的视图的槽**（C2135）

- **分支名不等于数据来源**。`renderView` 的每个分支 `load` 的必须是**它的渲染闭包真正读到的那些槽**——而渲染闭包会读到别人的槽。C2135 实测：`#month-changes`（钱包视图）与 `#dash-month-changes`（仪表盘）由**同一个** `renderMonthChanges()` 绘制，两者都读 `Live.dashboard`，而该槽此前只有仪表盘的 `loadDashboard()` 会写 ⇒ 钱包分支只调 `loadWallet()`（它只刷 `Live.wallet`）时，**会话在钱包视图上建立**（hash `#/wallet` 后登录；在钱包页登出再登录）那一格就永远是空的。
- **不变量**：对每个槽 `S`、每个 `renderView` 分支 `B` —— 若 `B` 的**渲染闭包**（`render…` 的传递调用集）里有人读 `Live.S`，则 `B` 的 **loader 闭包**（`load…` 的传递调用集 ∪ 会话级 `loadSession` 的闭包）里必须有人写 `Live.S`。`models` / `publicUrl` 是会话级数据（`loadSession` 装载、各视图共用）⇒ 把 `loadSession` 的闭包计入写者之后，**无需任何豁免清单**。
- **修法＝共享槽一个写者，装载事由每个渲染它的视图各做一次**：槽的写入收进 `refreshDashboard()`（`Live.dashboard` 的唯一写者，C2131 的纪律），`loadDashboard()` 与 `loadWallet()` 各 `await refreshDashboard();`。**不要让渲染函数自己去拉数据**（渲染保持纯同步；「先同步渲染缓存、再异步拉取」只允许发生在 `renderView` 的分支里）。
- **修前的脸**（jsdom 启真 `index.html` + 四脚本、只 stub `fetch`、驱动**真登录表单**）：`#/wallet` 页面上登录 ⇒ `#month-changes` 印「本月暂无变动」+ 净变化 `0`，而同一份 `/api/dashboard` 载荷在仪表盘上渲染正确（`-7.5` / 各类型行齐全），且**永不自愈**。**带 token 刷新看不到** —— boot 在 `DOMContentLoaded` 里**无条件** `renderView("dashboard")`，顺手就把槽装好了（这正是它长期潜伏的原因）。
- **CI 覆盖**：`src/state_gate.rs::every_view_branch_loads_each_slot_its_renderer_reads`（传递闭包 + 会话级写者；改前树**恰好**红在钱包那一支）。判别式自带牙齿对照：`Live.dashboardTrend` 不得被当成 `Live.dashboard`（标识符边界）、`//` 与 `/* */` 注释里的 `Live.x` 不得造出幻影读点、只写自己槽的 loader 必须判红、经 `refreshShared()` 间接写入必须判绿。**射程**：槽宇宙 = `Live` 字面量 ∪ 代码里出现过的 `Live.<名>`。⚠️ `Live` 字面量**漏登记**的槽（`Live.dashboardTrend` 未在字面量里声明）只是「字面量是不是唯一真源」的可读性问题 —— **不影响清缓存**：`Live.x = v` 会**新建**一个 own enumerable 属性，调用时的 `Object.keys(Live)` 就包含它（C2136 仪器实测：写后登出 ⇒ 该槽为 `null`；本节的旧说法「派生名册清不到它」已被证伪）。

## boot 不渲染视图：数据只在「会话已建立 + 它是当前目的地」时装载（C2136）

- **`renderView` 只有一个合法触发点：`switchView`**（＝当前目的地）。它做的是「先同步渲染缓存、再（登录时）异步装载」（见上节），所以任何**在会话建立之前**触发的 `renderView` 都必然:先按旧的/空的状态渲染一个**不在屏幕上**的视图，并在 `loggedIn()` 已为 true 时把它整套查询发出去。
- **修前的形状**（`app.js` 的 `DOMContentLoaded`）：`renderView("dashboard")` 被**无条件**调用，而它跑在 `restoreSession()` 之前 ⇒ 带 token 刷新时：
  1. **会话还不存在**，仪表盘那套就已经发了 —— 实测 `log[0] = GET /api/wallet`，会话请求 `/api/me` 才排第 2；
  2. 这些响应随后被 `loadSession()` 的 `resetSessionCaches()` **全部作废**；
  3. `enterApp() → switchView(目的地)` 再装一遍 ⇒ 一次 boot 里仪表盘那套查询**各发两次**（实测 14 个请求：`/api/dashboard`、趋势 `type=all&bucket=day`、`page=1&page_size=1`、`/api/sharings` 各 2 次，`/api/wallet` 3 次）；
  4. **目的地不是仪表盘也照拉**（刷新在 `#/transactions` 时仍白拉仪表盘那套 5 次）；
  5. **过期 token 最刺眼**：先发出去的 6 个请求各拿一次 401，`__atpLogout()` 被调用 **6** 次（`TOAST_MAX = 3`，用户看到 3 条一模一样的「登录已过期，请重新登录」）。
- **修法**：boot 只搭外壳（`renderNav()` / `bindEvents()` / 余额占位），**不渲染也不装载任何视图**；视图一律由 `switchView` 按当前目的地渲染装载（登录后由 `enterApp`、游客由 `enterGuest` 触发）。带 token 刷新不会白屏：`restoreSession()` 成功即 `enterApp()`，非 401 失败也照常 `enterApp()`（C2124），401 则 `api.js` 已回登录页。
- **不变量（`src/state_gate.rs::the_boot_handler_touches_no_view`）**：① boot 处理器体内**不得**调用视图层的「渲染器 / 装载器」（视图层名册**派生自** `renderView` 的各分支，不写第二份名册）；② `renderView(...)` 只许以**当前目的地**为实参（全仓唯一合法的一处是语言切换监听器里的 `renderView(activeView)`）；③ `switchView` **必须仍调用** `renderView`（防止矫枉过正 —— 把 boot 那句删掉之后顺手清空 `renderView` 的调用点，就得到一个什么都不渲染的空壳）。
- **为什么必须静态钉**：`renderDashboard()` 单独留在 boot（只渲染不装载）、或 `if (!api.getToken()) renderView("dashboard")`，都能让请求日志／通知计数全绿 —— 三者都只是**症状消失**。C2136 的 A/B：三种「最小改法」变体在探针上**全绿**，而门禁按形状收窄到「boot 不碰视图层」。
- **冒烟测试注意**（仓外探针）：① 判「仪表盘那套」时要连**查询形状**一起比 —— 交易视图自己也拉 `/api/transactions/trend`（`bucket=hour`），只按路径匹配会把别人的请求算进来（假红）；② 参数匹配要锚定（`page_size=1` 不能用裸子串，否则命中 `page_size=10`）；③ 计数不要数 DOM：`TOAST_MAX` 会把 6 条截成 3 条，用 `Object.defineProperty(window, "__atpLogout", { set })` 截住赋值再包装计数；④ 阴性对照腿＝**无 token** 的 boot（必须 0 个视图数据请求）。


## 模型身份：`provider/model`，不是数组下标（C2138）

- **位置不是身份**。`modelsToView()` 曾给每行发 `id: i`（数组下标），而「最近使用」把它**存进 `localStorage`**（`atp-recent-models`）⇒ 这个身份跨了渲染 / 跨了会话 / 跨了**数组**：
  - **跨数组**：游客兜底表 `data.js > MARKET` 是**另一张表**（7 行、id `1..7`、顺序与长度都不同），只是**数字上看起来**是同一个空间。实测：登录态用了 `xai/grok-4.6`（下标 5）→ 登出进游客市场，芯片写成 `google/gemini-3.1-pro`；下标 0（登录态第一行）在 1-based 的游客表里查无此号 ⇒ 芯片**整条消失**。
  - **跨渲染**：`/api/models` 按 `provider, model` 排序 ⇒ 上架 / 下架 / 改名任何一个模型，后面所有下标整体**位移**。实测：管理员加一个排在前面的模型后，芯片写成 `moonshot/kimi-k3`，而**点开那枚芯片打开的对话也是 kimi-k3**（显示上的错升级成动作上的错）。
- **约定**：**跨渲染 / 跨会话 / 跨数组的模型身份一律走 `modelKey(m)`**（= `provider + "/" + model`）；**数组下标只在生成本次渲染的那个数组里有意义**，不得进入视图行（`modelsToView` 不再发 `id`）、不得进 DOM 的 `data-*`、不得进 `localStorage`。三处身份载体（市场行展开 `data-mk-expand`、「使用」`data-use-model`、最近使用芯片 `data-recent-model`）都由 `esc(modelKey(m))` 产出，点击侧**原样传递**（不得再用 `Number(...)` 把身份串转回数字）。
- **存储层只认身份串**：`getRecentKeys()` 只接受 `typeof x === "string" && x.indexOf("/") > 0`；**旧版本存下来的下标无法被诚实地还原成某个模型**，按空处理、一次性丢弃（刻意的 —— 把它「尽力翻译」成某个模型正是本缺陷本身）。解析一律 `find((x) => modelKey(x) === key)`（`renderRecent` / `openChat` / `consumeModel`）。
- **不变量（`src/state_gate.rs::the_model_row_identity_is_the_model_not_its_position`）**：① `modelsToView` 的 `.map(` 回调**只许一个形参**、行对象里不得声明字段 `id`；② 三处 `data-*` 必须由 `modelKey(` 产出、点击侧不得出现 `Number(`；③ `modelKey` 全仓**只有一处定义**，体内同时提到 `provider` 与 `model`、从不提到 `id`；④ `markRecentUsed(...)` 的每个调用点都在写 `modelKey(...)`。
- **判别式注意**：渲染侧与读取侧**长得像**（`data-x="…"` vs `querySelector('[data-x="' + id + '"]')`）⇒ `renders_attr` 必须**同时**要求「属性后跟 `=`」**且**「这一行不是选择器查询」，否则消费者会被算成渲染点（门禁第一版正是这样假红的）。
- **冒烟测试注意**（仓外探针）：① 控制腿要落在**这条路径对该身份本来就成立**的会话里 —— 游客点「最近使用」芯片是被刻意拦住的（`chat.login.need`），把它写成控制腿会恒红（坑 #316）；② 断言必须**逐条目**判「叫的是用过的那个模型」（两个身份空间部分重叠，重叠的那一项看起来是对的，坑 #317）；③ 只有**目录位移**那条腿拒得掉「手工把游客表 id 对齐今日目录」这种竞争修法 —— 它骗得过游客市场那张脸（坑 #318）。

## 后端自造的显示文案：分界线在「数据字段 / 文案字段」（C2133）

- **咽喉只覆盖文案字段**：`api.js` 把后端 `error` 字段整串交给 `I18n.mapErr()`（词表 `ERR_MAP`），所以**错误文案**有兜底（C2129）。但**响应数据字段**是前端原样渲染的 —— 后端在数据字段里自造一句中文，`en` 界面上就是中文，而 `cargo test` 全绿。
- **不变量**：**显示文案归语言包，后端只回传数据或语言中性标记**。数据字段里的值要么来自 config / 库 / 用户输入（原值透传），要么是语言中性的机器值（空串 / `null` / 枚举名）。中文标签只允许出现在 `error` 字段（有词表）和邮件正文（无 locale 机制、中英双语）里。
- **修前两处可达**（都在 `en` 界面直接显示中文）：
  1. `src/routes/admin.rs` 的按部门聚合：`COALESCE(d.name, '（未分配）')` → `app.js` 的 `#usage-dept` 只过 `esc()`。任何 `dept_id IS NULL` 且本月有用量的用户都会让这行出现 —— 而**同一张页面**的成员表早就在用 `T("common.unassigned")`（同一个键、零新增）。
  2. `src/gateway.rs` 的 `/api/plans`：config 未写 `name` 时后端按 `type` 自造 `API（按量）` / `Token Plan` / `Coding Plan`；而 `config.example.toml` 与 `config.toml` 的 `[[plans]]` **全都**不写 `name` ⇒ 恒触发，上架表单的 Plan 下拉与上架成功的 toast 都读它。
- **改法**：① 无部门的桶改用**空串**（与同一个 handler 里 `users[].dept_name` 的 `COALESCE(d.name, '')` 同口径），前端 `d.name || T("common.unassigned")` 兜底；② `/api/plans` 的 `name` 改为 config **原值**（未配置即空串），前端新增 `planLabel(pl)`：有 `name` 用原文，否则按 `type` 取新键 `share.planName.paygo|token|coding`（下拉与 toast 共用这一个函数）；③ Plan 下拉框的重建判据从「建过没有」（一次性 `dataset.init`）改成**数据源**（`dataset.plansSrc`）——登录后首次渲染时 `/api/plans` 还在路上，兜底表会先建一次，一次性守卫会让它**赢到底**（实测：真实清单回来后下拉框不再重建，`en` 界面上仍是兜底表里的中文名）；级联填充函数也改成**调用时**读数据源，否则只登记一次的监听器会永远指着那份兜底表。
- **CI 覆盖**：`src/i18n_pack.rs` 三条 —— ① `backend_data_fields_are_language_neutral`：扫全部 `src/**/*.rs`，提取「以 `json!` **数据**字段（key ≠ `error`）交付的中文字面量」，其集合必须**恰好等于**已裁定豁免清单（两侧都有牙：新增一处变红、删掉豁免项也变红；清单只给 1 个名额 —— 它是**日落清单**，不是注册表，扩容要显式改那个数）。提取器必须能穿透 `let name = … "中文" …; json!({ "name": name })` 这层间接（计划名就是这种写法；不穿透就漏掉一半的类），并跳过嵌套 `json!`、跳过 `#[cfg(test)]`；② `backend_neutral_data_labels_are_localized_in_the_client`：两个渲染点必须**有**本地化兜底（`#usage-dept` 的 `barRow` 首参含 `T(`、`planLabel` 体内含 `pl.name` 与 `T("share.planName.…")`），且下拉框必须按**数据源**重建（不得退回一次性守卫）；③ `GET /api/admin/usage` 的运行期契约：无部门用户有用量时，桶名不得含 CJK（`src/routes/mod.rs` 的 router 测试）。
- **豁免清单为什么存在**：`src/routes/mod.rs` 注册接口的 `"name": name` 里那个默认用户名（`email.split('@').next().unwrap_or(...)`）是**用户数据**的默认值（同 `db.rs` 种子里的 `'管理员'`），不是后端自造的显示标签 —— 且 `split().next()` 恒 `Some`，该默认值不可达。豁免项带**理由**、且与提取结果**等价**（`==`，不是 `⊆`），所以它不会腐烂。
- **冒烟测试（仓外探针，jsdom 真 `index.html` + 四脚本、只 stub `fetch`、强制 `atp_lang=en`）**：腿 PRE（`origin/main` 的前端 + 老后端那两份载荷）红 `{B1,B2}`；腿 POST（工作树 + 语言中性载荷）10/10 绿；两条**竞争修法**腿各红在**不相交**的一半 —— 「只加 `planLabel`、保留一次性守卫」红 `{B2b,D2}`（下拉框里仍是兜底表的中文名）、「改前前端 + 老载荷」红 `{B1,B2,D1,E2}`（部门半张脸）。控制腿：真实部门名 `研发` 与 config 里配了 `name` 的 plan **原样透传**（本轴只约束**自造**标签）。
- **同轴未修（记录，勿顺手带上）**：`ui/js/data.js` 的 `PLANS[].name` 是**客户端**自带的一份显示标签（`API（按量）`、`Kimi Code 会员`…）。`/api/plans` 拉取**失败**时前端落回这张表，`en` 界面上就会显示它的中文名（成功路径已由 ③ 的重建判据修好）。它与本 PR 的**生产者**不同（客户端数据表 vs 后端响应字段），且需要先裁定「品牌名放行 / 通用名取语言包」的边界 —— 对照组：`provLabel()` 是**正确**写法（`I18n.lang === "zh"` 才用 `PROVIDER_LABELS`，`en` 直接回 id），`data.js` 的 PLANS 名可以照抄这个形状。
## 数据源由**会话状态**决定，不由「数据到没到」决定（C2140）

`ui/js/data.js` 开头写着它的契约（rant 2026-08-19T15:54:06）：

> 保留对象仅用于：游客市场渲染（`MARKET`）与上架表单兜底（`MODELS`/`PLANS`/`PROVIDERS`/`PROVIDER_LABELS`）；
> **登录态一律使用后端 API，绝不读取下列 mock 数据**。

契约里的判别式是**会话**（`loggedIn()`），不是**数据在不在**。写成 `Live.models ? 活目录 : D.某表`
看着像「有就用真的、没有就用兜底」，实际是「**登录态目录缺席时（请求失败 / 超时 / 还没到）拿游客表
当自己的数据**」。市场面曾有三个消费者这么写（每个都有注释复述着规则）：

- `renderMarketplace()` 的厂商下拉：`… : D.PROVIDERS` ⇒ 下拉里出现**本部署没有的厂商**（游客表 10 个，
  实例目录 6 行 5 个厂商），选了只会筛出 0 行；
- `renderRecent()` 的「最近使用」芯片：`… : D.MARKET` ⇒ 芯片画的是**游客市场**的模型名，而它的唯一
  消费者 `openChat()` 自带 `if (loggedIn() && !Live.models) … return` 守卫 ⇒ 这枚芯片**点开只会提示
  加载失败**（它在屏幕上是个会说谎的按钮）；
- `renderNav()` 的市场徽标：`… : D.MODELS.length` ⇒ 显示 **13**（上架表单的价格镜像行数），而实例目录
  6 行、游客市场 7 行 —— 13 是**第三个数**。

**指纹**：同一个 `renderMarketplace` 里，往下十来行的**兄弟**三元式把规则实现对了
（`let list = … (loggedIn() ? null : D.MARKET)`，并附注释「绝不 fallback D.MARKET」）—— 一行对、一行错、
判别式只差一个 `loggedIn()` ⇒ 漏修，不是取舍（与 C2128/C2139 同型：**先扫兄弟行，再判是不是漂移**）。

**约定**：

1. **市场面的数据源只有一处真源**：`marketRows()`（`null` = 登录态目录缺席）与 `marketProviders()`。
   列表 / 厂商下拉 / 最近使用 / 对话 / 徽标**全部**走它们 —— 表只在这一处读，`loggedIn()` 判别式只在这一处写。
   多一处读取就多一处「按数据到没到」的机会（本轮的三个缺陷正是这么长出来的）。
2. **登录态目录缺席就诚实地空着**：`marketRows()` 返回 `null` ⇒ 列表走 `loadErrorRow` + 重试（C2072 的
   降级态）、芯片不渲染、徽标不显示数字。空着不是缺陷 —— 假数据才是。
3. **`MODELS` / `PLANS` 是「上架表单的兜底表」，不是市场目录**（两张表行数与顺序都不同，
   各自的**行数**由 `src/catalog_gate.rs` 的 `MODEL_COUNT` / `MARKET_COUNT` 守，此处不抄数字）：
   二者**不得在同一条表达式里互为兜底**。
4. **游客路径是设计的一部分，不许顺手删**：`data.js` 的 `MARKET` / `PROVIDERS` 必须仍然存在且**被读**。
5. 控件按数据源重建时，`dataset` 标记要**区分三种状态**（`live` / `none` / `mock`）—— 把「登录态没数据」
   和「游客」记成同一个值，会让目录到达后控件不再重建（或每次重建）。

**CI 覆盖（`src/state_gate.rs::market_tables_follow_the_session_not_the_data`，三条规则各有独立的牙，
A/B 里各自有互不相交的红集）**：

1. **每条读市场表（`D.MARKET` / `D.PROVIDERS`）的代码行都必须自己按会话状态分支**（行内出现 `loggedIn` /
   `isGuest`）—— 判别式只写在这些读取点上，**零豁免清单**。注释里的提及不算：扫描器剔除 `//` 起始行、
   多行 `/* … */` 块内部的整行、行内成对的 `/* … */` 片段（坑 #309：只剥 `//` 的扫描器会被块注释里的
   字面标识符绊倒 —— 而本门禁的题眼正是「解释性文字会提到表名」）。
2. **同一行不得既读市场表又读上架表单表**（`D.MODELS` / `D.PLANS`）：徽标那一行正是这样把两套数据当成
   彼此的兜底。
3. **每张市场表只有一处读者**（`marketRows` / `marketProviders`）：既防「又多一处按数据分支的读取」，
   也防**过度纠正**——「干脆把 mock 全删掉」（`marketRows()` 返回 `null` 给所有人）会让某张表**没有**读者，
   游客市场随之变空；这条与探针的游客腿是同一件事的两侧（探针钉行为、这条钉形状）。

**为什么必须静态钉**：这三处不是「某一次渲染对不对」，而是**每条消费路径的形状** —— DOM 探针只看得到
当前那一次渲染出来的下拉 / 芯片 / 徽标。A/B 实测（每条腿都跑**两支**仪器）：

| 变体 | 门禁 | 探针 |
|---|---|---|
| 改前树（`git show HEAD:ui/js/app.js`） | 红 · 规则 1 | 红 `{A2,A3,A4}` |
| 竞争修法①：只修探针看得见的两张脸，徽标仍读 `D.MODELS` | 红 · 规则 2 | 红 `{A4}` |
| 竞争修法②：多一处**带会话判别**的读取（行为完全相同） | 红 · 规则 3（两个读者） | **绿** |
| 竞争修法③：过度纠正 —— 兜底表从 helper 里删掉 | 红 · 规则 3（没有读者） | 红 `{C2,C3}` |
| 行内**提到**会话判别、仍然用游客表（`isGuest ? D.PROVIDERS : D.PROVIDERS`） | **绿** | 红 `{A2}` |
| 修复树 | 绿 | 绿 14/14 |

⇒ 两条仪器各管一半：**门禁管形状**（能拒掉探针全绿的第二处读取），**探针管值**（能拒掉「形状对、值仍错」
的撒谎行）。前者比探针更严（实测第 3 行），后者比门禁更严（第 5 行）—— 如实记录，不假装一支够用。

**冒烟测试注意**（仓外探针，jsdom 启真 `index.html` + 四脚本、只 stub 并记账 `fetch`）：

- 「最近使用」芯片那张脸**需要夹具**：芯片 key 要同时存在于游客表与活目录（`deepseek/deepseek-flash`），
  否则守卫为真、芯片不渲染，缺陷看不见 —— 因此必须配一条**空 store 的对照腿**（`D1`）证明「红是因为夹具，
  不是机制天然如此」。
- 登录态腿里 `Live.models` 要真的**失败**（500），否则走的是另一条路径；且要有 `A1` 这条「列表已是诚实
  降级态」的对照腿 —— 缺陷不在列表，在旁边三张脸。
- 必须有**游客腿**（真点 `#guest-browse-btn`，`C0`–`C3`）作为对照组：游客下拉 = 游客表厂商、芯片 =
  游客市场模型、徽标 = `MARKET.length` —— 「把兜底表删掉/清空」式修法会在这里变红。

## 「总余额」卡：取值必须折进副标题具名的每一项（C2142）

管理视图（`renderAdmin` 的成员支）那张「总余额 / Total balance」卡的副标题本身就是**口径的陈述**：

```
stat(T("admin.emp.stats.total"), D.fmt(total) + " " + T("common.points"), T("admin.emp.stats.total.sub"))
                                          ↑ 合计                    ↑ "余额 + 赠送" / "balance + gift"
```

改前 `total = users.reduce((a, u) => a + (u.balance || 0), 0)` **只加永久余额** ⇒ 卡片比它正下方
「可用」列（`admin.emp.col.avail` = `balance + gift_balance`）的和**少掉全部赠送额**，而屏幕上写着的
公式说它加了。

**哪个方向才对，由产品自己的定义钉死**（不是偏好，所以「把副标题改成『余额』让两边对上」不是修法）：

1. `src/routes/wallet.rs` 的 `available = balance + gift_balance`；赠送点数是**可花的、会过期的真钱**
   （`gift.rs` 的过期清扫真的把它们从账户里划走）；
2. 用户自己看到的那张「余额」（侧栏 `#side-balance` / 仪表盘 `dash.balance`）取的就是 `available`
   （`loadSession` 里 `D.USER.balance = w.available`）⇒ 「总余额」= **Σ 成员的可用额**；
3. 同一张表的表注（`admin.emp.list.sub`）也写着「余额 / 赠送 / 可用（永久点数 + 每日赠送）」。

**约定**：

1. **一个汇总只能有一个口径，且必须与它自己的副标题同源**：叠加了成员合计的卡片，其取值表达式的
   **传递闭包**里必须读到副标题具名的**每一项**（抽成 helper 也行，规则只钉「读到了」）。
2. **副标题是合同，不许为了「对上」而删**：两包都必须同时具名两项；让卡片与一个被削弱的承诺一致，
   等于把这张卡「在说什么」抹掉。
3. **只约束这一条合计**：同函数里另有按月 token 的 reduce（用量报表），它不该被这条规则咬到
   （门禁对「只咬这一条」有对照断言）。

**CI 覆盖**（`src/state_gate.rs::the_admin_total_balance_card_sums_what_its_caption_names`，三条规则
各有独立的牙：卡片唯一且取值是标识符 / 合计闭包必须读到 `balance` **与** `gift_balance` 两项 / 两包副标题仍具名两项），附
`stat_value_argument`（嵌了调用与字符串的取值整段取出）、`assignment_statement`（跨行合计按圆括号配平整段取出，
自证不吞下一条语句）与 `caption_names_both_components`（「余额 + 赠送」「balance + gift」放行，「余额」「balance」判红）
的判别式自证。⚠️ 两项都钉是刻意的：只钉 `gift_balance` 会放行「合计里只剩赠送」这种把轴修反的写法；而用
`contains("balance")` 又会被 `gift_balance` 这个后缀满足（哑子串匹配）⇒ 判别式按**标识符 token** 比。

**为什么 CI 用静态门禁**：CI 里没有 JS 运行器，`cargo test` 是唯一能长期守住的关口；探针
（仓外）只用于本地证明**方向**（卡片值 == 同视图「可用」列的和；每行「可用」单元 ==
`balance + gift_balance`），并拒掉竞争修法。

## 会话余额是一个事实：一个来源，且取的是**可花额**那一半（C2145）

`D.USER.balance` 是「我还剩多少可花点数」这个事实在客户端的载体 —— 侧栏 `#side-balance`、钱包页、
聊天余额都印它。它的定义由产品给出：

```
wallet.rs:  "available": balance + gift_balance      // 赠送是可花、会过期的真钱（gift.rs 清扫真的划走）
```

**改前的形状**：这个数字有多个写者，其中 `inlineOpsTopup`（运营者给**自己**充值后的自刷新）
**自己又取了一次钱包载荷**，且只读 `w.balance`（永久额那一半）：

```
try { const w = await api.get("/api/wallet"); if (w) D.USER.balance = w.balance; … } catch (e) {}
```

`gift::ensure_daily_gift` 不在鉴权路径上，而由需要「可用余额含当日赠送」的读取点各自调用
（`forward`／`forward_stream` 与 `GET /api/wallet`）、**与角色无关** ⇒ 注册后 10 天赠送窗口内
运营者/管理员也有 `gift_balance > 0` ⇒ 给自己充值后侧栏**立刻少掉当天赠送额**，且永不自愈
（`loadSession` 只在会话建立时跑）；同一条路径还**绕过缓存槽的唯一写者**，`Live.wallet` 停在充值前的
载荷。实测 `balance=100 + gift=1`、充值 +100 ⇒ 屏幕 **200**、真值 **201**，`Live.wallet.available` 仍是 **101**。

**约定**：

1. **会话余额的绝对值只能取 `available`**：每一处 `D.USER.balance = …` 要么是**相对量**
   （`D.USER.balance ± x`，充值/消费的演示路径）、要么是错误兜底的字面 `0`，要么取 `available`。
2. **取钱包载荷的函数恰为 `{loadSession, refreshWallet}`**：`loadSession` 在 boot/登录时装上会话
   （此时还没有任何视图 loader），`refreshWallet` 是缓存槽 `Live.wallet` 的**唯一写者**。
   任何**第三处**取载荷的代码都同时犯错：自造「同一事实的第二个来源」却不更新缓存 ⇒ 数字与缓存漂移。
   ⇒ 需要「刷新自己的余额」的调用点一律调 **`refreshWallet()`**，不要自己取数。
3. **为「让屏幕上的数字对上」而只改字段不是修法**：保留那次多余的取数、把 `w.balance` 换成
   `w.available`，屏幕上数字对了，缓存仍是旧的（这正是被拒的竞争修法）。

**CI 覆盖**（`src/state_gate.rs::the_session_balance_has_one_source_and_it_is_the_spendable_half`，
三条规则各有独立的牙：赋值必须取可花额 / 取载荷的函数集合恰为那两处 / `Live.wallet` 的唯一写者仍是
`refreshWallet`），附 `session_balance_rhs`（只认重新绑定，`+=` / `==` / `!==` 都不是）、
`session_balance_rhs_is_relative` 与 `fetches_wallet_payload`（须同时有 `api.get(` 与端点 —— `Live`
字面量里那行 `wallet: null, // GET /api/wallet` 是代码 + 尾注释，只按端点匹配会幻影红）的判别式自证。

**为什么 CI 用静态门禁**：规则 2 钉的是「同一事实只有一个来源」这个**形状**，而 DOM 探针只能证明
「屏幕上数字对」—— 竞争修法在探针下全绿（仓外探针实测：修复树 9/9、改前树恰 `A2`/`A3`
两腿红、竞争者 8/9 被 `A3` 拒绝）。CI 里没有 JS 运行器，`cargo test` 是唯一能长期守住的关口。

## 运营成员表的「余额」列 = 可花额 = 用户自己所见（C2173）

- **一个词一个数**：全站把**不带限定的**「点数余额 / Points balance」绑给 `available = balance + gift_balance`（`common.balance` / `dash.balance` / `wallet.balance` 三处），把「**永久**点数 / Permanent points」绑给 `balance`（`wallet.forever` / `admin.emp.col.perm`）。运营成员表的列头用的正是**前者**（`ops.users.col.balance` zh「余额（点数）」/ en「Balance (pts)」），而取值只印 `u.balance` ⇒ 用户自己看 101、运营者看 100，差的正是「赠送」那一半（可花、会过期、真划走，`gift.rs` 清扫时真扣）。
- **修法**：取值折进 `gift_balance`，**与兄弟表逐字同形** —— `admin.emp.col.avail` 那一格早就是 `D.fmt((u.balance || 0) + (u.gift_balance || 0))`（同一个 PR 家族里写对了的范本）。**零新 i18n 键**。
- **CI 覆盖**：`src/state_gate.rs::the_ops_members_balance_cell_is_the_half_its_caption_names`（三规则：① 取值表达式按**标识符 token** 同时读到 `balance` 与 `gift_balance` ② 两包列头须落在**可花族**（标记由 `wallet.balance` 的包值派生）③ 反向：`admin.emp.col.perm` 仍只读 `balance`）。
- ⚠️ **射程**：门禁是**词法**的 —— 它证明取值**读到**两个字段、名字落在可花族，**不证明算术是 `+`**；行为由仓外仪器钉（19 腿；甲/乙两棵合法树全绿，三条「半个答案 / 化妆 / 自相矛盾」被拒）。

## 运营「上游 key 状态」卡的行计数用**这张卡自己的名词**（C2174）

- **一个词一个数**：`/api/ops/runtime` 的 `key_health` 每行是 `{provider,total,on,off}`，其中
  `total` 是 `COUNT(*)`（**全部状态**：`on` / `paused` / `off`＝软删/彻底下架）。而产品把
  「上架」严格绑给 `status='on'` —— 同屏正上方那张卡 `ops.stats.keys`（zh「上架 key 数」）
  数的是 `WHERE status='on'`，共享页也把「上架中」绑给 `status==='on'`、把含非 `on` 行的计数
  叫「历史」（`cnt.hist`）。于是这一行若把 `total` 称作「上架 key」，同一个词在同一个视口里
  就带了两个数（6 行／5 启用 vs 上面那张卡的 5）。
- **正确称谓在卡片自己身上**：这张卡的**标题**（`ops.keys.title` zh「上游 key 状态」）与**空态**
  （`ops.keys.empty`「尚未上架任何**上游 key**」）称这批行为「上游 key」；设计基线原型写的是
  `k.n + " 个上游 key"`。漂移发生在改版那一次（`09e4121` / #157 新造这组键时把「上游」改称
  「上架」），数据源（`COUNT(*)`，`85982e8` / #80）一字未改。
- **修法**：**改词不改数** —— `ops.keys.count` 与 `ops.keys.sub` 两包四串换回「上游 key /
  upstream key」族 ＋ `ui/index.html` 的 `data-i18n="ops.keys.sub"` 静态 fallback 同步
  ＋ `i18n.js?v=` 自增。**零新 i18n 键、零后端改动**。⛔ 不许把 `total` 改成只数 `on`
  （同一行的 pill「N 个停用 / 全部停用」会结构性恒绿＝把承诺删掉），也不许把同屏那张
  「上架 key 数」改宽（它的值确实只有 `on`）。
- **CI 覆盖**：`src/state_gate.rs::the_ops_key_rows_are_named_the_way_their_own_card_names_them`
  （R1 名词＝`ops.keys.title` 去掉末 token，**门禁里零手写词**；R2 计数行两包都含该名词；
  R3 同卡副标题也必须含（它给的是同一个数的另一个称呼）；R4 前置：两包三串齐、名词确实变短、
  两包 `ops.keys.*` 键集相等、三份语料各带这张卡的一部分；R5 阳性对照：两个占位符仍在）。
  配 `the_r2174_scanners_have_teeth`（名词派生 / 大小写 / **注释里的键名不算键**）。
- ⚠️ **射程与一条声明为盲的腿**：门禁是**词法**的 —— 它证「行计数的名词与卡片自己的标题同源」，
  **不证**屏幕上那一刻的文本（那半归 jsdom 探针），也**不证** `total` 的算法该不该含 `off` 行
  （那由 pill 的结构需求固定）。**盲区（由 `the_r2174_rules_have_teeth` 的变异体④实测）**：
  把**称谓整体**改成与数据不符的那一族（标题 ＋ 计数行 ＋ 副标题一起改、彼此自洽）门禁**全绿** ——
  挡它的是设计基线（原型写的就是「上游 key」）与运行期探针，不是这条词法规则。


## 表单控件的 property 式 `disabled`：必须有一个在**回收路径**上的清除点（R139）

- **唯一真源**：`ui/js/app.js::resetShareAvail()` —— 它把「七个单日 chip 的 `disabled` 清回
  `false`」收成一处；`showShareForm()`（每次重开表单）与 `afterOk()`（成功上架后回收）各调一次。
- **为什么必须有**：`HTMLFormElement.reset()` 只还原**值 / 勾选态**到默认值，**不清 `disabled`
  property**；而「每天」快捷勾选正是用 **property** 方式禁用单日 chip 的
  （`cb.disabled = allCb.checked`，从没进过 HTML 属性）。于是勾着「每天」成功上架一次之后，
  七枚 chip 是「未勾选 + 禁用」：点任何一天都无反应，表单卡片是静态 HTML ⇒ **整会话不自愈**。
- **写法约定**：任何「用 property 把一个**表单控件**禁成非 `false`」的写点，都必须在
  **回收闭包**里有一处同频道的 `.disabled = false`。回收闭包 = 调用 `form.reset()` 的那个函数的
  调用闭包 ∪ 打开表单卡片那个函数的闭包（两个根都从 `index.html` 派生，不写名册）。
- **门禁**：`src/state_gate.rs::a_form_control_disabled_by_the_property_is_cleared_on_the_recycle_path`
  三规则各有独立的牙（控件写者集合非空且频道能派生出 `<form>` / 卡片 id ／闭包里有同频道清除 ／
  回收宿主仍被调用），配 `the_form_recycle_path_scanners_have_teeth` 四条合成输入自证。
  **形状归门禁，事实归探针**（jsdom 驱动真上架表单：未修树恰 `{B1,B2}` 红、修复树 9/9 绿、
  竞争修法 `m_drop`（取消互斥）被 `{C3,C2,A3}` 拒绝）。

## 载荷签名覆盖所有输入，控件变更只有一个重拉触发器（C2146）

交易列表/趋势的请求体由**两份**状态渲染：列筛选（`txTable.filters`）与时间段
（`txRange` / `txCustomStart` / `txCustomEnd`）。而「缓存还新不新」的判据只有一处 ——
`renderTransactions()` 里的三元比对（`loadedPage` / `loadedPageSize` / **载荷签名**），
所以**签名必须覆盖每一个改变请求体的输入**：

```
function txQuerySig() {                      // 只此一处定义「载荷是什么」
  const f = txTable.filters || {};
  const cols = Object.keys(f).sort().map((k) => k + "=" + String(f[k] == null ? "" : f[k])).join("&");
  return cols + "|" + txRange + "|" + txCustomStart + "|" + txCustomEnd;
}
```

**改前的形状**：签名只哈希列筛选，于是三个时间段控件**各自补一次显式 `loadTransactions()`**。
补丁在「守卫也成立」时会并发第二次请求 —— `#tx-range` 处理器**先把页码重置为 1**，用户只要不在
第 1 页，`loadedPage !== page` 就让守卫自己发一次并 `return`，随后那句显式调用再发一次 ⇒
**两份逐字相同的列表请求（趋势请求也两遍）**。第 1 页上只有一次，所以它潜伏至今。

**约定**：

1. **`txQuerySig()` 是「交易载荷由什么决定」的唯一陈述**：新增任何一个会改变请求体的状态，
   都必须折进它；签名只取**状态值**。
2. **⚠️ 签名不得由 `txRangeParams()` 派生**：后者含「now − 窗口」的毫秒时间戳，每次调用都不同
   ⇒ 签名恒变 ⇒ 守卫每次渲染都重拉，**请求风暴**（比原缺陷更坏；探针实测请求数 3→3→2→4→5 递增）。
3. **控件的状态一改只调 `reloadTransactions()`**（它把「页码重置」与「重拉」当作同一个动作）：
   控件的绑定函数体内**不得**出现 `loadTransactions()` —— 守卫已经会按签名/页码决定要不要重拉。
4. **触发器的显式取数只在槽为空时用**（首次进入 / 上次失败时 `renderTransactions()` 只画降级态、不拉取），
   否则它必然与守卫重复拉取。

**CI 覆盖**（`src/state_gate.rs::the_transaction_payload_has_one_signature_and_one_reload_trigger`，
四条规则各有独立的牙：签名读时间段状态且不由 `txRangeParams()` 派生 / 控件绑定函数不自带取数 /
「重置页码 + 直接取数」的函数**恰好一个**且被四个控件共用 / 触发器提到 `!Live.transactions`）。
⚠️ 两个判别式陷阱都已在门禁里自证：`code_body()` **剥注释**（本轮的修法就在控件旁边写着两句提到
`loadTransactions()` 的解释，原文判定会把门禁自己判红）、`mentions_tx_loader()` 按**标识符 token**
比（`reloadTransactions()` **以** `loadTransactions()` 结尾 —— 子串匹配会让规则 2 在每一个修好的树上判红）。
控件归属不写名册：取**文件里第一个**「函数体含该控件字面量」的函数（`bindEvents` 内部还有嵌套函数，
「命中行之前最近声明的函数」会把归属判给那个嵌套函数）。

**为什么 CI 用静态门禁**：请求次数是运行期可观测量，但 CI 里没有 JS 运行器；探针
（仓外）只用于本地证明**方向**（改前树恰 `A1`/`B1` 红 = 第 2 页上改时间段发两遍列表 +
两遍趋势），并拒掉最诱人的错修（签名取 `txRangeParams()` ⇒ 请求风暴）。

## 载荷的**收据**由发起它的那次请求写，不由最后落地的响应「问一次现在」（R155）

`loadTransactions()` 在响应落地后写三条**收据**（`txTable.loadedPage` / `loadedPageSize` /
`loadedQuerySig`），`renderTransactions()` 的守卫拿它们跟**现在**的控件比对、不一致就重拉：

```js
const page = Math.max(1, txTable.page || 1);          // ← 发请求前的快照
const pageSize = Math.min(100, …);                    // ← 发请求前的快照
…
const [, trend] = await Promise.all([ … ]);
txTable.loadedPage = page;                            // ← 属于这次请求
txTable.loadedPageSize = pageSize;                    // ← 属于这次请求
txTable.loadedQuerySig = txQuerySig();                // ← 改前：**此刻**的活状态（缺陷所在）
```

1. **收据的右值必须取自发起它的那次请求**：签名在 `await` **之前**捕获（`const reqSig = txQuerySig();`），
   响应落地时**原样盖章**。三条收据描述的是**同一份响应**，其中两条一直是对的写法。
2. **凡「问一次现在」的收据都会自证清白**：守卫比对的也是**现在** ⇒ 印章与投影同源、比对恒成立。
   两次控件变更落在同一个 RTT 内时两个请求同时在飞，被取代的那个不带身份；它若**最后落地**，
   就被采纳并认证为当前 ⇒ 表格**永久**停在用户已经离开的筛选条件的行上，且此后零请求。
   （顺序到达时损害只是短暂的 —— 新的那份落地即纠正；永久的那条需要「被取代者后到」。）
3. **捕获的标识符必须是守卫比较的那个函数的值**：捕获一个常量会让守卫**恒不相等** ⇒ 每次渲染
   都重拉（请求风暴，比原缺陷更坏）；把捕获搬到 `await` **之后**是同形假修（问的仍是「现在的房间」）。

**CI 覆盖**：`src/state_gate.rs::the_receipt_is_written_by_the_request_that_issued_it` 四条规则
（R1 收据右值不得是一次调用 / R2 裸标识符右值须在同函数的第一个 `await` **之前**绑定 /
R3 签名收据捕获的标识符其初始化式必须调用**守卫比较的那个**函数 / R4 反向非空：守卫仍在且仍与
一次调用比较、名册与写入点非空），配 `the_r155_rules_have_teeth`（四个合成变异体各只打翻一条）、
`the_r155_rules_separate_the_variants` 与 `the_r155_extractor_lands_on_real_function_bodies`。

⚠️ **射程**：门禁是**词法**的 —— 它证明收据的右值被捕获、在 `await` 之前、且来自守卫比较的那个
函数，**不**证明屏幕上那一刻的行真的属于当前筛选（那一半归 jsdom 探针的 `A1/A2/A3` 腿）。
两个仪器在**纯代次版**（只丢弃被取代的响应、盖章那行照旧读活状态）上**不同判**：探针接受它
（终态正确、还少发一次请求），门禁**拒**它 —— 「收据的作者」在这条轴上是**同一个主张**，一份收据
要由两个机制分别保证才算真修。这个不对称是**故意**的、可测量的（见上列第三个测试）。

## 交易视图的 Token 数量：一个视图一种拼写，导出的数据列写**精确值**（R158）

一份 token 数量，**修前**有三张脸：

| 面 | 修前实现 | `1500` 的读数 |
|---|---|---|
| 汇总卡（`renderTxSummary`） | `fmtM`：K 档 `Math.round(n / 1000) + "K"` | `"2K"` |
| 表格行（`txsToView`） | `fmtTokens`：K 档 `(n / 1000).toFixed(1)` 去尾零 | `"1.5K"` |
| CSV 导出（`exportTxCsv`） | 直接写**单元格的显示串** | `"1.5K"`（数据列里是文本，不可求和） |

- **唯一真源**：一行数量的拼写只有 `fmtTokens` 一条规则。汇总卡**委派**给它
  （`const fmtM = fmtTokens;`），不再自带 `Math.round` 那条同族实现。
- **导出写精确值**：四个 Token 列读视图模型里的 `<…>Raw` **数字**，换算走单元格悬停
  （`title`）用的 `fmtTokensExact` —— 「悬停所声明的精确值」就是这一层，文件里此前没有任何出口。
- **为什么必须有**：卡片是**它下面那些行**的合计；筛到只剩一行时，卡片与行印的是同一个数却是
  两种拼写（`2K` vs `1.5K`）。而**线上数据永远落在分叉的那一档**（2026-09 实测：47 万行里
  99.92% 的 `tokens` 在 K 档、`max(tokens) = 494 795`，M 档零行）⇒ 「M 档两条规则恰好相同」
  这个唯一的辩解**在真实数据上不可达**。
- **CI 覆盖**：`src/state_gate.rs::the_transactions_view_states_one_token_quantity_one_way`
  四条规则各有独立的牙 —— R1 汇总卡不自带拼写字面量；R2 汇总卡**委派** `fmtTokens`；
  R3 导出四列全部写 `<…>Raw` 且经悬停那层的 helper（一个不漏）；R4（**反向**）四个单元格仍印
  缩写字段（挡「把屏幕降级成精确值、让文件显得对」的过度纠正）。配三条自证：
  `the_r158_roster_is_real`（字段改名即红）、`the_r158_scanners_have_teeth`、
  `the_r158_rules_separate_the_variants`（五个变体，每个变异**只翻它针对的那一条**规则）。
- ⚠️ **射程**：门禁是**词法**的 —— 它证明汇总卡**委派**给 `fmtTokens`（而不是「卡片自己算出来的
  数恰好相等」），也**不**证明 `fmtTokens` 的实现在数值上等于「悬停所声明的那个精确值」；
  后一半由 DOM 仪器在它所跑的树上覆盖（导出 == 悬停值）。**形状归门禁，事实归探针**。

## 设置卡片里的控件：要么接线，要么明确标成惰性（C2148）

「账户 / 通知 / 偏好」三张配置卡里的每个表单控件，只有两种合法状态：

1. **接线**：值真的流进产品代码（或被绑上监听器 —— 按钮没有值可读）；
2. **明确标成惰性**：`readonly` / `disabled`，**且卡里给一句本地化说明**（两包都有该键）。

「看上去能操作、输入却没有任何消费者」不是第三种状态，是缺陷。改前的三张脸：

| 控件 | 它缺的那一半 |
|------|--------------|
| `#settings-nickname` | 可编辑、由真实 `/api/me` 填，但**全仓没有写昵称的后端路径**（`UPDATE users` 只写 `dept_id`/`verified`/`password_hash`）⇒ 输入在下一次 `renderSettings` 被真名抹掉 |
| `#prefs-model` | 由真实 `/api/models` 填、看着能选，但**无监听 / 无存储键 / 全仓无消费者**（`openChat()` 只在「最近使用」芯片处被调用，自带模型实参） |
| 三枚通知开关 | 渲染成**已勾选**，**无 id / 无 name / 无人读** —— 仓内没有通知子系统 |

**判据是「同卡兄弟」与「仓内成例」**（⇒ 漏修而非取舍）：同卡的邮箱早已 `readonly` + 一句提示
（`09e4121` / #157 那次重设计**同时**删掉了同卡那个早已无监听的「保存」按钮、给邮箱标了惰性，
**独漏昵称**）；偏好卡的语言 / 主题 / 密度三个控件都持久化并生效；「能力尚未开放」的成例是
`#withdraw-btn`（`disabled` + 「提现暂不支持」）。

**约定**：

1. **没接线的控件必须标惰性并解释**——禁用而不解释，用户分不清「未开放」与「坏了」；
2. **接了线的控件不得标惰性**——「一键全禁用」会把语言 / 主题 / 密度一起打死（门禁规则 1 双向）；
3. **「加个监听器 + 写进 localStorage」不算接线**：值写进存储但**没有任何读取方**，
   只是把静默丢弃换成了静默囤积（这是本轴最诱人的半修，探针与门禁都拒它）；
4. **惰性说明必须是本地化键**，两包俱在——否则 en 界面直接把原始键名显示给用户。

**CI 覆盖**（`src/state_gate.rs::settings_controls_are_either_live_or_marked_inert`）：
射程 = 设置视图里 `settings.account` / `settings.notify` / `settings.prefs` 三张卡的区段
（密钥卡不在射程内，它的接线另有既有门禁）——「三张卡」是**显式登记**的射程，不靠漏扫。
规则 1 双向（`inert ⟺ ¬consumed`）、规则 2 惰性控件 ⇒ 卡内有 `hint` 且键两包俱在、
规则 3 空集守卫。配套
`the_settings_control_extractors_have_teeth` 用合成输入钉住判别式：只填不读 / 只存不读 /
读进局部变量给重渲染用，三者都**不算**消费；值作为非存储调用的实参才算（含单选组的
`name` 句柄）；且**无 id / 无 name 的控件永远算未接线**（那三枚开关就靠这条抓）。
⚠️ HTML 注释先剥掉再断言（修法自己就会在控件旁写解释性注释）。

**为什么 CI 用静态门禁**：仓外探针能证明屏幕上的事实（jsdom 真启动四脚本、
驱动真控件）—— 改前树恰 7 条轴腿红、修复树 14/14、两条竞争修法分别被 `D1`（过度纠正）与
`A2`（持久化但不消费）拒掉；但 CI 里没有 JS 运行器，长期守住这条约定的是上面那条静态门禁
（原地变异 6/6 如声明：未修树红、过度纠正红、半修红、只标记不解释红、只写一包红、修复树绿）。


## 口令下限以「字符」计（R96）

- **唯一真源**：`src/routes/mod.rs::MIN_PASSWORD_CHARS`（字符数）。三处请求校验（register /
  reset-password / change-password）一律经 `password_too_short()`，**不得**再写 `pw.len() < N`
  —— Rust 的 `String::len()` 是 UTF-8 **字节**数，`密码abc`（5 字符 / 9 字节）会被它放行。
- **四张脸必须同单位**：设计基线原型的注册占位符「至少 8 位」（`docs/prototype/` 的
  `aitokenpool-console.html`；`ui/index.html` 的注册框**不承载**这句宣告）· i18n 两包
  `err.weakPassword` · `i18n.js` 的 ERR_MAP 字面量（服务端返回的原话）· 客户端守卫。任一处改成
  「字节」都不算修法：下限是**字符**，改宣告等于把缺陷写进文档。
- **客户端**：`Array.from(pw).length`（Unicode 标量值），**不是** `pw.length`（UTF-16 code
  unit）。emoji 一个字符在 `.length` 里是 2 ⇒ 与后端 `chars().count()` 逐标量对齐。
- **门禁**：`src/state_gate.rs::the_password_minimum_is_counted_in_the_unit_its_message_names`
  四规则（服务端必须走 helper／客户端必须 `Array.from`／四处载体 N 与单位一致且 N == Rust 常量／
  站点形状 3+1）。**形状归门禁，事实归 `src/routes/mod.rs` 的两条边界测试**（都在 `mod tests`
  里读语言包取 N，不写死）：

  - `password_minimum_is_counted_in_characters_not_bytes` —— 钉单位（含 emoji 那一格）；
  - `register_rejects_a_password_short_in_characters_long_in_bytes` —— 钉端点行为。

  屏幕侧那一半由本地 jsdom 仪器钉（仓内 CI 无 JS 运行器）。

## 静态 `data-i18n` 属性归语言层所有，不属于它的子元素（C2150）

`applyStatic()`（`ui/js/i18n.js`）对每个 `[data-i18n]` 元素执行 `innerHTML = t(key)`。
因此**一个已经带文本 `data-i18n` 的元素，不能同时指望它子元素上的语言层钩子生效** ——
祖先那一步会把后代元素连同它自己的 `data-i18n*` 属性一起从文档里摘掉；随后循环再对那个
**已分离**的节点设值，无异常、无效果（jsdom 实测 `isConnected === false`）。

改前的两张脸：

| 位置 | 缺陷 |
|------|------|
| `index.html` 加额申请卡片 | `<h3 data-i18n="admin.raise.title">加额申请 <span data-i18n="admin.raise.sub">（…）</span></h3>` —— 两个包的值都是**纯文本**，子 `span` 被摘掉 ⇒ 提示「（成员申请 → 管理员批准 / 驳回）」**两种语言都不显示**，且 `app.js` 只写 `#raise-requests`、从不重画那个 `h3` ⇒ **永不恢复** |
| `index.html` 登录页底 | `<p data-i18n="login.foot">…<a id="reg-link" data-i18n="login.register">注册</a>…</p>` —— 值**自带**同样的标记（含 `id="reg-link"`），复原后文本正确、点击是 document 委托在 `app.js` 里按 `t.id` 匹配 ⇒ **行为无损**；但那个属性是死的 ⇒ 键 `login.register` 沦为只喂死钩子的孤儿 |

**约定**：

1. 带文本 `data-i18n` 的元素**内部不得**再出现任何 `data-i18n*` 属性。要在一行里放两段文案，
   写成**兄弟**元素（成例：`wallet.hint` + `wallet.tx` + `wallet.hint.suffix` 那个 `<p class="wallet-hint">`，
   父元素不带 `data-i18n`）。
2. **值自带宽标记**是另一种合法形态（`login.brand.headline` 的值含 `<span class="nb">`、
   `ops.users.sub` 含 `<strong>`、`login.foot` 含两个 `<a>`）—— 之所以有效，是因为**值自己把它写了出来**。
   只在该标记必须携带 `id` 等属性时才用它；否则用兄弟元素。
3. **只有文本属性会砸后代**：`data-i18n-title` / `data-i18n-label` / `data-i18n-ph` 走 `setAttribute`，
   各写一个属性，子标记原样保留。故 `select#tx-range`（带 `data-i18n-title`）里的五个
   `<option data-i18n="tx.range.*">`、以及 `div#help-panel`（带 `data-i18n-label`）里的
   `<strong data-i18n="help.title">` 都是**合法**形态。
4. 两种既有门禁都看不见这类缺陷：`every_static_i18n_attribute_resolves` 只问「键在不在两个包里」，
   而「按文本找引用」的死键扫描会看到键的**字面量就写在 `index.html` 里** ⇒ 判「有人用」。

**CI 覆盖**（`src/i18n_pack.rs::no_data_i18n_attribute_nests_inside_a_data_i18n_element`）：
对 `index.html` 做标签栈扫描，`data-i18n*` 属性落在带文本 `data-i18n` 的祖先内部即红；
先剥 HTML 注释（注释里的标记不参与结构），空元素/自闭合不入栈，属性值里的 `>` 不截断标签
（判别式由 `nested_i18n_detector_detects_injected_defects` 用合成输入钉住）。**零豁免清单**。
扫描器另报三个阳性对照（起始标签数、文本载体数、EOF 未闭合栈），避免「0 违规」被误读成「扫描器瞎了」。

⚠️ **射程只到「嵌套」这一条轴**：A/B 里那条竞争修法 `m_drop_parent`（把祖先的 `data-i18n` 整个删掉，
例如让 `<h3>` 不带钩子）**确能让本门禁通过** —— 它真的消掉了嵌套。但它换来的是**另一条轴**上的缺陷：
那位祖先的文案从此不再本地化，键 `admin.raise.title` 沦为**孤儿**（除语言包外零引用，实测孤儿集
恰好 +1）。**写下这段时**孤儿键无人守、本次不入射程，A/B 如实记录这条腿按声明为 GREEN、而不是
伪装成被拒绝 —— 但那条轴**今天已有守卫**：`src/i18n_pack.rs::every_pack_key_reaches_a_consumer`
（见上文「整包可达性」一节）断言「计算出的不可达集合 == `UNREACHABLE_PACK_KEYS`」**精确相等** ⇒
`m_drop_parent` 这种修法今天会被它拒掉（那位祖先的键落入不可达集合，而日落清单不会自己变长）。

⚠️ **本次未覆盖的边界**（已测量、非盲区）：`data-i18n*` 属性若落在**被 JS 整体替换内容的容器**里
（`app.js` 对某 id 做 `innerHTML =`）同样是死的。今日实测为 **0 处**，故未建门禁 ——
该判定的词法近似（按 id 找 `innerHTML =`）比本条脆弱，留待需要时再收。

## 趋势图的聚合粒度：由**实际请求窗口**决定，不由控件值决定（R165）

**契约**：`txTrendBucket()` 的返回值必须是**真正发出去的请求窗口**的函数。窗口真源只有一个 ——
`txRangeParams()`（`ui/js/app.js`），它同时也是请求串的构造者。因此 `txTrendBucket()` 读**它**，
而不是再解释一遍 `#tx-range` 的选项值。

**为什么**：`all`（全部时间）与「自定义 + 两个输入框都空」拼出的**列表请求逐字相同**（都无边界 ——
`txRangeParams()` 在 `custom` 且两个输入框皆空时返回 `""`），而旧实现按控件值分别给出 `week` / `hour`：
原来那张「控件值 → 粒度」的表里，`custom` 分支把跨度**从输入框**算（空 ⇒ 跨度 0 天 ⇒ `hour`），
`all` 分支按窗口（无界 ⇒ `week`）。⇒ 同一份数据、同一个请求，两条粒度。
另一副面孔：`TX_TREND_MAX_COLS = 40` 把 x 轴**锚在右端**，小时粒度下最多画**最近约 40 小时**，
却按 `MM-DD HH:00` 标尺自称。

**射程**（#341）：门禁 `state_gate::the_trend_grain_derives_from_the_query_not_from_the_control`
是**词法**的 —— 它证明该函数体内**没有** `#tx-range` 的选项值字面量、**调用了** `txRangeParams`，
并给返回的粒度字面量划界（`{hour, day, week}`）。它**不**证明阈值（3.5 / 60 天）取得对，
也不证明 `URLSearchParams` 解出的跨度与请求里的 `now` 逐毫秒一致 —— 那些由 jsdom 探针
在它所跑的那棵树上覆盖。

## 交易表的列头箭头：**一个主张、三处载体**（R164）

**契约**：`txTable.sort` 是排序状态的**唯一真源**，而列头的 ▲/▼ 描述的是**整个数据集**的顺序
—— 既然列表由服务端分页（`pageRows = data`），这个主张就必须同时投影到三处，缺一处箭头就在撒谎：

1. **列表请求**带 `&sort=` / `&dir=`（`txSortParams()`）—— 且**只**接在列表请求上：趋势按时间桶
   聚合，行序对它的语义没有意义（对趋势也发排序参数＝又一个「口径被搬走」）；
2. **载荷签名** `txQuerySig()` 覆盖它 —— 少了这一段，点列头只改状态、签名不变 ⇒ 守卫认定载荷没变、
   不重拉 ⇒ **箭头动了而列表不动**（比原缺陷更坏，C2146 同族）；
3. **本地排序为声明了 `serverSort` 的表让路**（`if (state.sort.length && !(serverPaging && serverSort))`）
   —— 开关由**调用点**声明，条件必须**整条**读（`!(a && b)` 自带括号）。

**为什么**：`#135` 把交易列表改成服务端分页后，本地排序只排**传进来的那一页**，而箭头/`tx.sort.title`
说的是整张表 —— 排序停在它出生的地方（静态原型 #7），分页没有跟着走。

**服务端**：用户串**永不**进入 `ORDER BY`。`src/routes/wallet.rs::TX_SORT_KEYS` 是唯一白名单
（11 键，与 `ui/js/app.js::TX_COLUMNS` 的 `key` **逐键相同**），`tx_sort_expr` 翻成表达式，
`tx_order_by` 渲染并**恒**在尾部加 `, t.id DESC`（分页锚：非唯一排序会让相邻页的边界不确定 ——
同一行出现两次、另一行永不出现）；未知键 / 键与方向个数不匹配 / 非法方向 ⇒ 400，且与 `type`
同款「先校验、后取锁」。

**射程**（#341）：门禁 `state_gate::the_sort_indicator_and_the_order_by_share_one_source` 是**词法**的
—— 它证明三处载体都读同一个状态、白名单与列名册**精确相等**、`ORDER BY {…}` 由白名单守卫的构造器
渲染、`q.sort`/`q.dir` **只**在那一处绑定里被采。它**不**证明运行期行真的按全局顺序排（那是 jsdom
探针（仓外）的职责，`cargo test` 里没有 JS 运行器），也不证明 `ORDER BY` 语义本身
（那是 `src/routes/wallet.rs` 的行为测试）。

## 共享行的「动作」与「结局文案」必须由同一条目给出（C2153）

共享 key 有**三个**状态，三个都可达：`PATCH /api/sharings/:id` 接受 `on` / `paused` / `off`
（`off` 是软删），而 `GET /api/sharings` **不做状态过滤** ⇒ 软删过的行仍在列表里。
行内按钮按**当前状态**三值取（暂停 / 恢复 / 重新上架，`SHARE_STATUS` 三状态各有徽标），
而结局消息按**下一状态**取 —— 两半一旦分开写，就会分叉：

```js
// 改前：动作三值，结局两值
(s.status === "on" ? T("share.toggle.pause")
  : s.status === "paused" ? T("share.toggle.resume") : T("share.toggle.relist"))   // 按钮：三值
const next = s.status === "on" ? "paused" : "on";                                   // ← 只有两个值
toast(next === "paused" ? T("share.toggle.paused", …) : T("share.toggle.resumed", …));
```

`off → on`（重新上架）因此被报成「已恢复 …」：按钮写「重新上架 / Re-list」、toast 写
「已恢复 / Resumed sharing of …」。命名那个分支的键 **`share.toggle.relisted` 两个包都在、无人可达** ——
**「不可达的键」正是「丢了一条分支」的指纹**（该键是孤儿集里第一个被证实为**活缺陷**的）。
溯源＝漂移而非取舍：`68f9f70`（#86）起按钮就是三值，`89963f3`（#94「zero mock」）把三分支的 mock
切换换成两值三目式 —— 按钮留下三值、结局塌成两值。
**零账号复现**：共享页 → 删除某条（软删 `off`，行仍在）→ 按钮变「重新上架」→ 点击 → toast 谎报「已恢复」。

**约定**：

1. **一张表一处真源**：`const SHARE_TOGGLE = { 状态: { label, next, outcome } }` —— 按钮的**动作标签**、
   它做完之后的**下一状态**、以及**结局文案键**，由**同一条目**给出。两个消费者都只读这张表
   （`shareToggle(s.status)`），结构上不可能再分叉。
2. **表的键集必须等于 `SHARE_STATUS` 的键集**（两侧都从源码推出来，不写花名册）：徽标认识的状态，
   切换表都必须有对应条目。后端将来加第四个状态时，漏进表的那一个会被门禁看见。
3. **处理器不许自己挑结局**：`toggleSharing` 体内不得出现 `share.toggle.*` 字面量、不得按状态
   **字面量**（`"on"` / `"paused"` / `"off"`）分支，且必须与按钮那一段标记**共用同一个访问器**。
4. **`label` 与 `outcome` 两列逐条目唯一**、`next` 不得指向自己：把三条压成两条 = 又有一个动作
   被报成另一个动作的结局。

**CI 覆盖**（`src/state_gate.rs::the_sharing_toggle_outcome_comes_from_the_same_entry_as_its_action`）：
四条断言各有独立的牙 —— ① 全文件 `share.toggle.*` 字面量只在表内（表外出现 = 有人自己挑结局）；
② 表覆盖状态集且两列逐条目唯一、`next` 不自环、键**两包俱在**；③ 处理器不挑结局且与按钮同源；
④ 条目数 == 状态数。判别式自证用**合成输入**：注释里的表不算表（先经 `code_text_by_line` 剥注释）、
字符串里的花括号不参与配对、嵌套对象的键不算外层键、`xlabel` 不是 `label`（坑 #333 的边界），
以及**在缺陷形状上取空集 / 在修复形状上取到那一个访问器**的对照。
处理器是**推**出来的：把状态交给 `/api/sharings/` 的端点里，**恰好一个**是「由状态推出」的
（把状态写成字面量的那些是删除这类直接端点）—— 多于一个即两条各自解释状态的路径。

**为什么 CI 用静态门禁**：`cargo test` 里没有 JS 运行器。仓外仪器（jsdom、真四脚本、
真导航 → 真按钮 → 真 PATCH、读 `#toast-wrap`，`expect` 逐腿声明）实测：改前树 `10/10 as declared`
且恰 `A2`/`A3`/`Z1` 三条轴腿红（en 与 zh 两包都错）、修复树 `10/10` 全绿、竞争修法（把**按钮**也
塌成两值、让两边"一致"）`5/10` 红 —— 仪器钉得住方向；「删键」式逃逸也被拒（断言打在**渲染文本**上）。

⚠️ **射程**：门禁是**词法**的 —— 它证明结局键**来自**那张表，不证明 `entry.next` 与 `entry.outcome`
取的是同一字段（把 `outcome` 写成 `label` 的门禁看不出来，仪器能）。静态门禁挡的是**形状**
（两侧各自解释状态），值是探针在它所跑的那棵树上覆盖的。

## 市场工具栏的计数按**行（模型）**计数（C2172）

- **单位由它汇总的那张表决定**：`#mk-count` 数的是**过滤后的模型行数**（`marketRows()` → `/api/models`，一行一个模型），所以文案必须与同一张表的**行身份列**同单位 —— `ui/index.html` 的 `<th data-i18n="mk.col.providerModel">厂商 / 模型</th>`。旧值 `cnt.on`「{n} 个在售 key」把**模型行数**印成「**key** 数」，而同屏既有「无 key」的行、又有「可用 · 3 key」的行 ⇒ 同一张表里数字与单位互相打脸（夹具 `Σkey = 6 ≠ 4 行`）。改名 `cnt.models`（zh「{n} 个模型」/ en「{n} models」）**净键数不变**（每包改 1 个键名），且不留一个「名字在撒谎」的键。
- **CI 覆盖**：`src/i18n_pack.rs::the_marketplace_count_is_expressed_in_the_unit_of_its_rows`（五条规则：计数键从 `app.js` 派生 / 行身份键从 `index.html` 派生 / 两包都须含行单位词 / 两包都不得含 `share.col.key` 的 key 词 / `mk.avail.` pill 族仍用同一把尺子）。
- ⚠️ **射程**：门禁钉**单位**不钉**数值**；删掉**一个**填充位点门禁看不见（位点数一起降）⇒ 数值与「不许把计数删掉」由仓外仪器的 `F1/F2/P0b/T1` 腿钉。本轴**不新增也不删除**任何包键，也**不动** `UNREACHABLE_PACK_KEYS`。
  （旧值那枚「同值的孤儿键」`mk.count` 已在队列更早的一跳 `pack-key-shrink`（PR #270）里被删掉 ⇒ 本轴落地时这段文案在包里只此一处。）


## 共享行的 plan 显示名：一个来源，四个渲染点（C2157）

共享行（`/api/sharings` 的 `keys.plan`）只存**配置 id**；显示名必须由**语言包感知**的解析器从 id 派生，
而不是把 id 直接印出来。此前同屏两个口径：上架下拉与成功 toast 印标签（`DeepSeek · API（按量）`），
而共享表单元格（`#share-body`）与仪表盘「我的共享」卡（`#dash-sharings`）印 id
（`DeepSeek · deepseek-paygo`）。

**约定（三条，缺一不可）**：

1. **一对 helper 就是全部**：`planList()` 是两张 plan 表（`Live.plans` / `D.PLANS`）的**唯一**合读点，
   `planById(id)` 是**唯一**的 id→plan 解析，`planLabelById(id)` 是**唯一**的「存储 id → 标签」产出；
   渲染点消费**派生值**（`esc(s.plan)`），不得再内联 `s.plan || "API"`。未知 id（config 变更后的陈旧 id）
   由 `planLabelById` 原样返回 —— 语言中性，与旧行为一致。
2. **解析器判别式必须覆盖全部解析器**：`i18n_pack::backend_neutral_data_labels_are_localized_in_the_client`
   的判别式接受 `planLabel(` **或** `planLabelById(`。锚在单个函数名上会把第二个合法入口判成红
   （同族：#347「名字不是唯一载体」）—— 要放宽的是**判别式**，不是把 helper 改名去迁就子串。
3. **跨视图的槽：每个渲染它的分支都要接上写者**：`renderDashboard` 经 `sharingsToView` →
   `planLabelById` 读 `Live.plans`，因此该槽的唯一写者 `refreshPlans()` 必须由 `loadSharing()`
   **和** `loadDashboard()` 各调一次（与 C2135 的 `refreshDashboard()` 同形）。少一个分支，会话若在
   该视图上建立就只拿得到兜底表（卡片显示**类型级**标签而非该 plan 的名字），且**永不自愈**。

⚠️ **射程**：门禁是**词法**的 —— 它证明四个渲染点渲染的是派生值、`sharingsToView` 的 `plan:` 走了
`planLabelById`、`planLabelById` 不读 `name`（兜底表 `D.PLANS[].name` 是中文硬编码，C2133 ⛔ 未修）。
它**不**证明运行期标签取到的是哪一支 —— 那是 jsdom 仪器的职责，而 `cargo test` 里没有 JS 运行器。

## 运营卡「上游 key 状态」：判定语必须说数据说的那件事（C2158）

`keys` 表只有 `status`（`on` / `paused` / `off`），`/api/ops/runtime` 只回 `total` / `on` / `off`
（`off = total − on`，由后端 `SUM(CASE WHEN status='on' …)` 算出）—— **后端不产出任何「健康」信号**。
而这张卡曾把「停用」渲染成「异常 / 全部失败」、并把「全部停用」涂成 `pill-danger`：用户**暂停自己的
key**（正常操作）于是让运营者看到红色故障警报，而屏幕上的句子（「上游 key 健康」「{n} 个异常」）
宣称的是一份**并不存在**的数据。

**约定（三条，缺一不可）**：

1. **键名即语义**：判定语键名**不得**出现 `healthy` / `abnormal` / `failed` / `fail` / `error` /
   `down` / `unhealthy`（比对的是**键名**，不是文案 —— 改文案不改键名仍红）。键名会撒谎，
   门禁就钉不住它：三态键是 `ops.keys.allOn` / `someOff` / `allOff`。
2. **消费到的键必须已登记**：运营卡的 key 状态块只允许用 `{allOn, someOff, allOff, count, empty}`
   —— 另起一个未登记的新判定语键＝偷偷换一套口径。
3. **反向：三个状态臂必须都被渲染**：`allOn` / `someOff` / `allOff` 各至少出现一次。
   删掉 pill 不是修法（判定语要说得更准，不是不说）。
4. **配色是同一个主张**：`off >= total` 用 `pill-muted`（中性），**不是** `pill-danger` ——
   红/警告是「故障」的词法，而数据支持不了故障。`off === 0` 保持 `pill-ok`、部分停用保持 `pill-warn`。
   `pill` 类名另有**两处合法用户**（`PILL_CLS` 表、部门额度耗尽卡）⇒ 判据钉**渲染点**，不是裸类名。

门禁：`i18n_pack::the_ops_key_health_pill_names_the_state_it_counts`（规则 1–3）
＋ `i18n_pack::the_ops_key_state_scanners_have_teeth`（两条判别式的合成自证）。

⚠️ **射程**：门禁是**词法**的 —— 它证明**键名与键集**，**不**证明渲染出来的**句子**与数据一致。
那一半由仓外 jsdom 仪器承接（`A1`–`A4` / `B1` / `C1` 机制腿：共享页真暂停一枚 key →
真 `PATCH` → 回运营视图，该厂商行不得变成红色故障态）。两半**互补**且已实测：把**文案**改对而
**键名**照旧的竞争修法，探针**接受**（屏幕上的句子是对的）、门禁**拒绝**（键名仍在宣称健康）。


## 交易类型的枚举文案：一处枚举 = 具名每一种**生产者真会写**的类型（R99，2026-09-22）

`src/routes/wallet.rs::TX_FILTER_TYPES` 声明 6 个**受理**值
（`consume earn topup gift expire withdraw`），其中 `withdraw` 至今**没有 writer**
（该数组自己的文档注释就写着这点）。UI 有**三处**手抄这份枚举：钱包页脚注
`wallet.hint.suffix`、交易页副标题 `view.transactions.sub`、仪表盘「交易笔数」副标题
`dash.trades.sub`。`expire` 在 C2050/C2051 变成一条**真账本行**（赠送过期真扣余额、
真出现在交易表的类型列与导出 CSV）之后，三处**一处都没跟着走** —— 屏幕上写
「涵盖消费、收益、充值、提现、赠送」，而同屏的交易表里就有一行「过期」。一个事实、三处载体，
抄漏的永远是同一项。

**约定**：把交易类型的集合写进文案时，必须具名**生产者会写出来的每一种**类型；且用词必须与
`tx.type.*` 标签**逐字**一致（尺子就是该包自己的标签值，大小写不敏感的子串）—— 即
「页面上要用表格给这个类型起的那个名字」。所以英文原本的派生词
（`Consumption` / `earnings` / `top-ups` / `withdrawals` / `gifts`）既不能被校验、也和
`tx.type.*` 不是同一个词，随本次一并改回标签词。

门禁：`state_gate::the_transaction_type_prose_names_every_type_the_writers_write`（规则 1–4，
期望值**全部派生**、零手写类型名）
＋ `state_gate::the_r99_rules_have_teeth`（八条变体腿：pre-fix／半修／新 writer／写了未受理的类型／
受理了没标签的类型／单边空标签／两条被声明的盲区）
＋ `state_gate::the_r99_extractors_have_teeth` 与 `state_gate::the_r99_bound_parameter_producer_is_loud`
（提取器自证与「绑定参数必须响亮报错」）。

1. **前置**：语料 ≥ 20 个源文件、生产写入点 ≥ 2、写入类型 ≥ 2（空集上的集合断言会假绿）。
2. **具名**：值里具名**过半**写入类型的键构成「名册」，名册里**每个键 × 每种语言**都必须具名
   **全体**写入类型。
3. **形状**：两个包的键集合相等；`tx.type.<t>` 的标签必须**两个包都非空**。
4. **三明治 `写入 ⊆ 受理 ⊆ 有标签`**：写入集合 ← 每条生产 `INSERT INTO transactions` 在
   **`type` 那一列**写的字面量（不是「这段字面量里任意一个 `'…'`」—— 否则 `'成功'` / `'m'`
   会被算成类型）；受理集合 ← `TX_FILTER_TYPES`（该数组自称「新增类型时只改这里」）。
   这条挡住两类「新类型落地时漏一处」：写了未受理的类型（线上筛不到）、受理了没标签的类型
   （表里印出 `tx.type.refund` 这样的**裸键**）。

⚠️ **射程**：门禁是**词法**的 —— 它证「名册里每处散文都写了那些类型的名字」，**不**证屏幕上
那一刻真的显示这句话（那一半归 jsdom 探针的 A/B 腿：真 boot ＋ 真登录 ＋ 读那三处文案的**文本**）。

⚠️ **三个故意的盲区**（都是**声明**，不是漏判）：
① 「过半」是声明 —— 具名 ≤ 半数写入类型的键**永远**不进名册（`tx.summary.net.sub`
「收益 − 消费」正是这种：它说的是**差**，不是枚举）；
② 名册是**推导**出来的 ⇒ 把某处文案删空、或把键连同绑定一起删掉，本门禁**沉默** ——
那是「让承诺消失」而非「让承诺成真」，挡它的是探针与
`i18n_pack::every_pack_key_reaches_a_consumer`；
③ 写入点必须是**字面量**：将来若有 writer 把类型做成绑定参数（`?1`），门禁**当场报错**，
而不是静默漏掉那个写入点。

⛔ 本轴**刻意不读** `ui/README.md`：名册是从**制品**推导的，若再钉一行手写契约，
同一事实就有了两个来源 —— 那正是本轴要消灭的漂移。本文件「页面清单」第 5 条的枚举是**文档**，
不是门禁的尺子。

## 被拒绝的视图切换：调用方必须知道「没进去」，并落到**本身份的家**（R163，2026-09-25）

- **两张脸，一处根**。`switchView(id)` 是「换视图」的唯一入口，先过身份守卫（游客只进市场；
  管理视图仅 `admin`；运营视图仅 `ops`），守卫拒绝时 `toast` 一句然后**直接返回**。屏幕上有
  东西时这是对的（用户点了个进不去的入口，留在原地看着提示）；**会话建立那一刻**不一样 ——
  C2136 之后 boot 只搭外壳（`renderNav()` / `bindEvents()` / 余额占位），C2137 删掉了 boot 里那句
  无条件 `renderView("dashboard")` ⇒ 那一刻**什么都没渲染过**，DOM 还是静态骨架。而
  `enterApp()` 的目的地取自 URL hash（刷新 / 换账号都带上一次的 hash）⇒ 一个指向「当前身份进不去」
  的 hash 会让用户**用一个 toast 换来一块从没人渲染过的骨架屏**：`#dash-stats` / `#dash-trend` /
  `#dash-month-changes` / `#dash-sharings` 全空、此后**零请求**、整会话不自愈
  （`enterApp` 只在会话建立那一刻跑一次）。
- **可达**：① 同浏览器换账号（`exitGuest()` 不清 `location.hash`）② `#/ops` 对**所有人**恒真
  （`ops` 角色至今没有生产者，见 R162 的在册轴）③ 过期 token 后换账号。
- **约定**：**切换器报告结果，调用方消费它，兜底目标按身份取**。
  1. `switchView` 的**每一个**拒绝都 `return false;`，成功路径以 `return true;` 收尾；
  2. 会话建立时唯一那条「把 hash 解析结果交给切换器」的语句必须带兜底：
     `if (!switchView(viewFromHash() || "dashboard")) switchView(homeView());`；
  3. 兜底目标**必须**由**身份**派生（`homeView()` ＝ 游客 `marketplace`、登录用户 `dashboard`）——
     游客的家不是仪表盘（`GUEST_VIEWS` 之外），无条件重定向会**再撞一次访客守卫**（实测：
     丢解释性 toast ＋ `RangeError: Maximum call stack size exceeded`）；
  4. 反向：`switchView` **不得**在自己的体内再调用自己。
  ⛔ 不得先算一个 `mayEnter(id)` 再决定目的地 —— 那会把守卫里那句解释性 toast 吞掉（探针 `D1` 当场红）。
- **门禁**：`state_gate::the_refused_view_switch_never_leaves_an_unrendered_view`（规则 1–4，函数名
  **全部派生**、期望值零手写）
  ＋ `state_gate::the_r163_roster_is_real`（提取器自证 ＋ 两半一起退回缺陷形状的对照）
  ＋ `state_gate::the_r163_rules_have_teeth`（四条变体腿各翻一条）。
- ⚠️ **射程**：门禁是**静态词法**的 —— 它证「拒绝被报告」「调用方兜底」「兜底按身份取」三件
  **形状**，**不**证屏幕上真的渲染出了内容，也不证 `#/ops` 对所有人恒真的前提（`ops` 角色的
  可达性是另一条在册轴，方向待裁定）。浏览器事实与症状归 jsdom 探针（11 腿：`base` 恰
  `B1`/`B2`/`B3`/`F1` 红、`fix` 全绿、竞争修法 `m_redirect` 被 `E1`/`E3` 拒）。
  两台仪器各自能看见对方看不见的东西（C2148／R168／R173 同款分工）。
- ⚠️ **与 R173 的接口**：R173 的规则原先是「`switchView` 里**每一个** `return` 都在 `kbdClear()`
  之前」。R163 让成功路径也有了返回值（**函数体最后一条语句**上的 `return true;`）—— 它天然落在
  清除之后，语义完全正确。判据因此按 R173 声明原话（「每一个 `return` **守卫**」）收紧：
  只豁免**末尾那一条语句上**的 `return`，其后的任何 `return` 仍算守卫、仍判红
  （`r173_is_last_statement`）。

## 后端错误文案的**书写形态**：提取器读不到的写法等于没写（R86，2026-09-27）

- **契约**：后端每一处用户可见错误文案，值都必须**直接写在站点上**——`json!({ "error": "…" })` /
  `json!({ "error": format!("…") })` / `err_json(StatusCode::X, "…")`；或者是以 `{` 开头的
  结构化信封（网关那条 `{"error":{"message":…}}`，它的 `message` 由调用方给，按设计进不了文案语料）。
- **不变量**：**不得**把文案的书写交给一个接收 `String` 的助手或闭包再转手（
  `let bad = |msg: String| … json!({ "error": msg })`）。`src/i18n_pack.rs::backend_error_literals`
  是**词法**提取器：值写成裸标识符时它读不到 —— 于是那个站点**既不报错也不计数**，
  `every_backend_error_message_reaches_the_wordlist`（C2129）在它身上**恒真**。
  实证：交易列表的排序校验三条 400（`src/routes/wallet.rs::tx_order_by`）曾这样产出，
  en 模式下这三条一直显示中文而 `cargo test` 全绿（#284 引入，**晚于**词表门禁 35 个 PR）。
  修法就是把信封写回调用点——仓内其余 60 余处都是这个形状。
- **门禁**：`src/i18n_pack.rs::every_error_key_site_has_a_readable_write_form`。语料由
  `backend_source_candidates()` 从**文件系统**推出（`src/*.rs` ＋ `src/routes/*.rs` ⇒ 新增文件
  自动进射程），只读 `#[cfg(test)]` 之前的生产区、先剥注释。它先做**阳性对照**（逐文件比对
  「扫描器看见的可读站点数」与「提取器读出的文案条数」，不一致＝扫描器瞎了），再断言
  `Opaque` 站点为零，最后核对两个**站点计数**常量（`READABLE_ERROR_WRITE_SITES` /
  `STRUCTURED_ERROR_WRITE_SITES`）——所以新增或改动一条错误文案要顺手改那个常量，它是
  「仪器没瞎」的定量读数。规则与提取器**共用** `error_value_pos` / `err_json_value_pos`
  （射程同源是结构上的，不靠注释同步）。牙齿在
  `error_write_form_scanner_detects_injected_defects`（三种形态 ＋ 三种**不是站点**的写法：
  值位置的 `"error"`、match 臂、`fn err_json(` 定义处）。
- **插值文案在包里的写法**：这三条带运行期插值（`sort 必须为 {} 之一`…），`ERR_MAP` 只登记
  插值符之前的**稳定前缀**，包里的句子是**通用的**（`err.txSortKeyInvalid` ＝「排序键无效」/
  "Invalid sort key"，同 `err.txTypeInvalid` 的写法）——`mapErr` 走的是 `T(key)`，带
  `{}` 占位符的句子在那里不会被插值。
- ⚠️ **射程**：门禁是**词法**的 —— 它证的是**值的书写形态**（不是裸标识符），**不证**屏幕上或
  响应体里那一刻的文案。运行期那半**没有仪器**，而且**刻意不留**：前端**发不出**非法
  `sort`/`dir`（R164 的门禁把服务端白名单与前端列名册钉在同一个 build 上），只有直接调 API 的
  客户端才够得着这三条 400——所以这是一条 **API 契约／一致性**约束与**门禁盲区**的结构修复，
  不是用户可见的界面缺陷。

## 不引用仓库外的仪器文件名（R94，2026-09-27）

证明「另一半」的那些仪器（jsdom 探针 / Python 编译门禁 / 编辑表 / 预检单 …）住在**仓库外**，
从未进仓 —— 根因就是本文档反复写的那句：**CI 里没有 JS 运行器**，`cargo test` 是唯一能长期
守住的关口。因此源码注释与本文档里写它们的**文件名**，对任何读者都是一条**打不开的死链**。

- **约定**：只说「哪一半由谁证」，**不写文件名**。`src/state_gate.rs` 的 R165 一块是这条约定的
  先例（「仪器住在仓外，故此处不写文件名 —— #606」）。需要指仪器时写它的**种类**（「仓外 jsdom
  探针」「落地轮的编译器门禁」「落地轮编辑表」），或干脆写「那半归 jsdom 探针」。
- **门禁**：`src/citation_gate.rs::every_citation_names_a_file_the_repository_has`。语料＝仓库树里的
  文本文件（`rs`/`md`/`js`/`html`/`css`/`toml`/`yml`，运行期走盘 ⇒ 新增文件自动进射程）；
  对 `.rs` 只取**注释正文**（字符串字面量掩成空格 —— 站点按定义写在注释里，而门禁自己的合成夹具
  写在字符串里）。站点＝被**单反引号**包裹、整体形如文件名的 token；判词＝basename 命中会话仪器
  命名（`^[rc][0-9]+[-_]`）**且**仓库里没有同名文件。
- ⚠️ **射程**：判据是**命名形态 ＋ 在场检查**，**不**证明「任意非仓库引用」。刻意不报四类：
  运行期产物（`<data>/config.toml`）、**否定**陈述（「仓库没有 `ui/package.json`」）、历史条目
  （「Removed `data/models.example.json`」）、占位符（`aitokenpool-transactions-YYYYMMDD.csv`）——
  它们要么真是运行期事实、要么正因为不存在才这么写。阳性对照断言语料里确有 ≥200 个反引号
  文件名（否则「0 条违规」与「扫描器是瞎的」读数相同）。

## 共享列表的 Key 列：印**服务端**的脱敏串（R111，2026-09-28）

`GET /api/sharings` 的每一行里 `key` 已经是服务端的成品：`src/routes/sharing.rs::sharing_row`
解密库里的密文后交给 `mask_upstream_key`（前 2 位 + `-` + 后 4 位；存着的 key ≤6 字符、或解密
失败时 = 整串掩码）。前端**拿不到明文**，所以它在自己的表格里再「脱敏」一遍只能是**对成品的
二次加工**。

- **约定**：`#share-body` 的 Key 格直接印行自己的那个字段（`esc(s.key)`），与设置页 API Key 表同规
  —— `renderSettings` 那一格也是原样印 `/api/api-keys` 返回的脱敏值。删掉的 `maskKey` 是**同一事实
  的第二份实现**：它的 `key.length <= 8` 分支两个返回值**逐字相同**（`d70e032` 原型至今从未被数据
  走到 —— 当年那批 mock key 全比 8 个字符长），而服务端给整串掩码时它会把 4 个星号印成 11 个。
- **门禁**：`src/state_gate.rs::the_sharing_list_prints_the_mask_the_server_made`，四条规则各有一条
  独立的牙 —— ① 那一格印的是**裸成员表达式**（不是调用）② 它具名的字段正是行映射器
  （`sharingsToView`）原样透传的那个 ③ 服务端**确实**把掩码写进那个字段（值经绑定链走到本文件里
  产出整串掩码的那个 `fn`；服务端不再脱敏时这条红 —— 那一刻「原样印」就成了泄露）④ 前端**没有
  第二份实现**（`app.js` 的任何函数体都不得出现服务端那个掩码字面量）。掩码字面量与掩码函数名
  都从 `sharing.rs` **派生**，⛔ 不写快照。
- ⚠️ **射程**：**词法** —— 证「那一格印的是谁的值、值从哪来」，**不证**屏幕上的像素（仓内 CI 无
  JS 运行器，与本文档其余形状门禁同款）。

## 样式表的选择器必须落在元素上（R132，2026-09-30）

- **不变量**：`ui/css/style.css` 里每一个 `.类` / `#id` 选择器都必须有主人 —— 那个名字得以**标识符边界**出现在**应用语料**（`ui/index.html` 标记 ＋ `ui/js/*.js` 脚本，类名有一半是 JS 动态拼出来的）或**设计基线语料**（`docs/prototype/aitokenpool-console.html`，`style.css` 文件头自己声明的那个）里。
- **为什么单列一条**：一条谁都不带的规则**今天仍然生效**（写一个 `class="wallet-note"` 照样拿到 12px），所以它比一条已经删掉的规则更能骗人 —— 读者看到的是活着的组件规则，而它服务的元素早就没了。R132 一次删掉四条这样的规则：`.demo-hint`（元素随 #90 演示数据清理走掉）· `.login-divider`（#159 起标记改用原型规范名 `.divider`，旧名只留了一句「历史别名」注释）· `.wallet-note`（#156 把元素改写成 `.wallet-hero-note`，旧规则原地留下）· `.sidebar #toggle-mode-btn`（要藏的按钮从来没进过产品，同段清单里的 `#logout-btn` 却是活的）。
- **`.delta` 刻意保留**：原型 `statCard()` 会真的吐出 `<div class="delta ok">`，它是设计基线词汇、不是残留 —— 这也是把原型语料算进来的原因（实测全表只有它靠这条腿过）。
- **门禁** `src/layout_gate.rs::every_selector_lands_on_an_element`（R4；token 名册从选择器文本派生，脚本名册借用 `js_gate` 那份 ⇒ 新增 `ui/js/*.js` 不会被静默漏掉，⛔ 零手写类名清单）。
- ⚠️ **射程**：**词法**且刻意**宽口径** —— 它证「这个名字有落点」，**不证**落点就是它要服务的东西（注释里、字符串里、别处的死代码里的一次同名出现都算数；提到名字 ≠ 穿在身上，与 `js_gate` 同源），也**不**证屏幕上的像素。原型语料是一个**刻意的逃生口**（原型里出现过的任何词都放行）。

## 共享上架 / 编辑表单的 `key` 三态（R134，2026-09-30）

- **不变量**：服务端只把**掩码成品**（`sharing_row` 的 `mask_upstream_key`：前 2 位 + `-` + 后 4 位）交给前端，所以编辑表单里那个 key 输入框的语义是「**留空 / 省略 = 保留原密文**，填新值 = 加密替换」。掩码串**只进 `placeholder`**（用户看得见它是什么），**绝不进 `value`** —— 进了 `value` 就会被当成新 key 提交，后端把掩码加密写回 `encrypted_key`，原 key 永久失效（之后每次调用 401），而界面**没有任何异常提示**：列表照旧印掩码、行照旧在架。
- **一份入口**：上架与编辑**共用** `#share-form-card` 这一张行内表单（模式只由模块级的 `editingShareId` 决定），也**共用**一份请求载荷（`sharePayload`）、一份校验、一份时段编码 —— 镜像后端 `create` / `patch` 共用 `validate_listing` 的形状。⛔ 不新建第二张表单，也不做「行内就地编辑整行」。
- **门禁** `src/state_gate.rs::the_share_edit_form_never_submits_the_stored_key_mask`，三条规则的输入**全部派生**（字段选择器取自「守卫绑定 → 元素读」那条链，成员名取自载荷里那个赋值本身，⛔ `#sf-key` / `key` 一个都不写死在门禁里）：
  - **R1** 载荷里那个成员只有一个入口 —— 可提交字段的 `value`，且**只在非空时**才带上（载荷字面量里不得出现该成员，否则它就是无条件带上的）；
  - **R2** 可提交字段的**每一个**程序化写点都只写空串 ⇒ 框里的内容只能来自用户键入；
  - **R3** 反：掩码必须**真的**被显示 —— 该字段的 `placeholder` 写点唯一，且它的入参来自共享行的那个成员（少一句提示，用户就不知道框里为什么是空的）。
  - 配 `the_r134_roster_is_derived`（派生出的选择器 / 成员名 / 载荷构造器都真的落在活树上）、`the_r134_rules_have_teeth`（四个变异体各只打翻它针对的那一条）、`the_r134_scanners_have_teeth`（判别式对形状相近的输入给否；派生链断掉时是**全红**、不是全绿）。
- ⚠️ **射程**：**词法** —— 证「掩码的去处只有 `placeholder`、载荷里那份只能来自用户键入」，**不证**浏览器里那一刻的行为（那半归 jsdom 探针，仓内 CI 无 JS 运行器，与本文档其余形状门禁同款）。

## 选项模板里插进去的裸变量必须过 `esc()`（R71，2026-09-30）

- **不变量**：`ui/js/app.js` 用字符串拼接造 `<option>` 的地方，凡把**服务端 / 配置来的值**插进 `value="…"` 属性或选项文本，都必须过 `esc()` —— 这两处是 HTML 上下文，裸插一个含 `& < > " '` 的名字会破格（`value` 槽还能提前闭合属性、注入标记）。这不是取舍，是本文件的成文约定（`esc()` 通篇在用，本文档「关键词高亮」一节也把它当既有前提）：同一份值（`Live.models` → `m.model`）在 `renderPrefModels()` 里两槽都转义，在 `fillModels()` 里两槽全裸；作者在 Plan / 厂商两处的**文本**槽已经加了 `esc(`，只是**属性值**那半没加 —— 同一句判据只加了一半（与 #308「成功率 —%」同形）。
- **射程边界（诚实）**：`models` 表没有字符集约束（`validate_common` 只查非空 / 价格 / `currency`）⇒ 一个含元字符的 `provider`/`model` 能让下拉破格、含标记就是注入。**今天仓内没有任何目录值含元字符 ⇒ 无可达症状**，属**潜在**缺陷（同 #307 的诚实边界）。
- **门禁** `src/option_escape_gate.rs::every_option_template_interpolation_is_escaped`：在 `ui/js/*.js` 的**字符串字面量**里枚举选项标签（内容有 `<option` 无 `</option>` ＝开标签，其**紧随其后的那个操作数**是属性值槽；有 `</option>` ＝闭合，其**紧挨着的前一个操作数**是文本槽），任一槽是**裸取值**（标识符 / 点号成员路径，如 `p` / `m.model` / `pl.id`）即红。名册从源码现读、期望值零硬编码；另配三条自证 —— ① **结构性阳性对照** `the_scanner_reads_every_option_tag_the_sources_carry`（源码里 `<option`/`</option>` 的出现次数 == 扫描器在字面量里数到的 ⇒ 同时证「没漏字面量」与「没把注释 / 正则字面量当代码」）② `the_judge_ignores_builders_that_only_exist_in_comments` ③ `the_judge_reddens_on_a_bare_interpolation_in_the_real_corpus`（在真语料上还原一处裸插值必须被点名，且断言**注入前那一行本来干净**）。
- ⚠️ **刻意的豁免**：**函数调用形式一律放行** —— 空选项的标签就是 `T("…")`，`esc(…)` / `D.fmt(…)` / `String(…)` 都算「产出可信串或预渲染片段」。所以它证的是「**没有裸变量被原样插进选项模板**」，**不证**每个调用返回值都转过义（将来有人写个 `String(p)` 当帮凶，本门禁看不见）；也只看 `ui/js/*.js`，不看 `ui/index.html` 的静态 `<option>`（那些没有插值）。
- ⚠️ **射程**：**词法** —— 与本文档其余形状门禁同款，证「槽里的操作数是不是裸的」，**不证**浏览器里那一刻的 DOM（那半归 jsdom 探针；仓内 CI 无 JS 运行器）。

## 交易页列表从读模型取数（rant 2026-10-15T16:25:04.530850+08:00 验收项 2，2026-10-15）

> **明细保留窗口的默认值同期改为 10 分钟**（验收项 1）：`[rollup] retain_minutes` 默认由
> `43200`（30 天）改为 `10`，示例配置同步。窗口外的那段历史不丢 —— 它由本节说的分钟汇总行承载，
> 交易的说明句因此不再把边界换算成「天」（那会变成「最近 0 天」），而是直接说**边界那一刻**。

- **数据源**：`GET /api/transactions` 的**行与 `total` 都读读模型** `tx_facts`（＝分钟级汇总行 ∪
  未折叠明细，`src/tx_facts.rs`）。此前列表读裸 `transactions` ⇒ 「真实明细只留一小段」等于
  「交易页只答得出那一小段」；现在更早的历史以**分钟汇总行**的形式照样列得出来，`total` 与列表
  **同源**（`COUNT(*)` 数的是视图有几行 ＝ 能翻出来的行数，页码数不会与行数对不上）。
- **每行带 `row_count`**（＝本行代表多少条真实明细；未折叠明细恒 1）＝**行粒度**由行自己交代：
  `txRowCount()` 是唯一写者，`> 1` 时在类型列后渲染 `×N`（悬停文案 `tx.row.bucket`）。页面因此
  **不把汇总行当作单条真实明细**。⚠️ 汇总行的 `id` 是**行身份**（两条臂各自的主键，只用来让
  `LIMIT/OFFSET` 的页边界确定），**不是**「哪一笔交易」，前端交易语境不读它。
- **分钟桶的交界**：折叠按 `id` 分批 ⇒ 某一分钟可能一半已折进桶、一半还在尾巴，于是**同一分钟
  在列表里出现不止一行**（一行汇总 ＋ 若干行明细）。这是刻意的呈现、不是重复：两截互斥，
  `SUM(row_count)` 仍等于那一分钟的真实明细条数，而「这一行代表几条」由每行的 `×N` 交代
  （夹具 `src/tx_facts.rs::a_minute_folded_in_half_still_adds_up`）。
- **时间口径**：汇总行**只有分钟**（视图的汇总臂时间列就是 16 字符的分钟桶）⇒ `fmtPrecise()`
  在源串没有秒时**不再补 `:00`**（补出来的秒是伪造的精度；与 C2111/C2126 同一条规则：单元格只说
  源串说过的话）。CSV 导出用同一个 helper，故两处一致。
- **`counterpart` 不再发布**（汇总行没有它，前端交易语境零消费点）：`txsToView()` 与 CSV 都不读它，
  列表的 11 列口径不变。
- **聚合口径不变**：账本仍读原始 `transactions`（账单是权威）；`summary.entries` 仍是**条数**
  （`SUM(row_count)`，折叠对它不可见），`total` 是**行数** ⇒ 两者**刻意不是同一个数**，差额就是
  被折进桶里的条数。
- **门禁** `src/tx_facts_gate.rs`（R97）随之改写：**R2** 从「读视图的查询必须聚合、且不得数行数」
  改成「**每一处读法都必须声明粒度** —— 聚合（含 `SUM(`）／逐行（含 `row_count`）／数行数
  （`COUNT(`）」；**新增 R4**「列表真的在视图上」：一处逐行读法（带 `row_count`）**且**一处行数
  统计（`COUNT(`）必须存在 —— R1/R2/R3 全是「不许」，只剩它们时「列表搬回原始表」照样全绿，
  门禁就守不住本轮的成果（这条正是验收项 5 的变异腿）。数「**条数**」必须 `SUM(row_count)`
  那半归**事实**管（分母：`tx_facts.rs::counting_view_rows_is_not_counting_calls`）。
- **门禁 R1 的判据随本轮改写**（rant 的 R5，2026-10-15）：原判据「窗口必须盖住列表自己提供的
  每一个预设区间」建立在本轮已消失的前提上（「列表**永远**只能从明细表答」）。新判据是两半：
  ①窗口必须能用**分钟**表达（示例配置里读不到 `retain_minutes` 即红 —— 天粒度写不出「10 分钟」）；
  ②窗口比最深预设浅时，「欠」只能由**列表不再从明细表取数**来还（判据：列表端点的函数体里不再
  出现 `FROM transactions`）。**不是**把规则删掉：谁把列表搬回明细表，这条立刻重新生效。
  两条都做过 A/B（配置退回按天 ⇒ 只 R1 红；列表搬回明细表 ⇒ 只 R1 红）。

## 明细缺口的说明必须长在「缺口」上，不许长在「列表空」上（R105，2026-10-09；判据随验收项 2 改读读模型，2026-10-15）

- **不变量（2026-10-15 起）**：列表与「共 N 条」也读**同一个读模型** ⇒ R105 时代的「卡片答得出、
  列表答不出」的**分叉没有了**。那两个数今天说的是**行粒度**：`summary.entries` 是**条数**
  （`SUM(row_count)`）、`total` 是**行数**（`COUNT(*)`）⇒ `entries ≥ total`，差额就是被折进桶里的
  条数（行粒度由每行的 `×N` 交代，见上一节）。说明那句（`tx.empty.archived`）仍必须由**两个数的差**
  决定出现与否（`summary.entries − total > 0`），**不是**由「列表空不空」决定 —— 「只在一条明细都没有
  时才解释」正好让说明只在**最不需要它**的场合发射：零行态本来就有「没有匹配的记录」，用户已经知道
  没东西可看，而屏上有一批汇总行时，屏幕上一个字都不说。
- **一处判据、两个插槽**：判据只有一处（`txArchivedNoteText()`，读服务端随响应发布的 `detail_since`
  与 `summary.entries`）；「这句话落在哪儿」交给两个消费者 —— 明细还有行（`total > 0`）时由
  `renderTxArchivedNote()` 常驻在 `#tx-archived-note`（在 `renderTransactions()` 里每次重算），
  一条明细都没有时交给表格自己的零行态副标题（`txArchivedEmptySub()`）。⚠️ 列表改读读模型后
  `entries > 0 ⇒ total > 0`（每条命中至少占一行）⇒ 零行态那条插槽**今天不可达**（保留是因为
  判据只有一处、插槽是位置的选择；门禁只证那句话到得了页面）。
  ⛔ 两个插槽**同时**说 ⇒
  同一句话在一屏上出现两遍，也是缺陷（仓外探针有专门一条腿）。这不是「按列表空不空决定要不要说」
  —— 两种状态**都在说**，区别只是**落在哪儿**。
- **门禁** `src/tx_retention_gate.rs` 的 R4（第四条规则）：「盖不住的无界区间必须把边界说给页面」。
  消费侧的形状判据落在**一个具名的生产函数**上：① 以缺口为准（`entries` 与 `total` 在同一行相遇）
  ② 不带「列表非空就不解释」的闸门 ③ 除定义行之外**还被调用**过（定义了没人调 ⇒ 屏幕上什么都没有）。
  函数名**不写死**：走查器自己在源码里找「最内层的同时出现边界字段名与披露文案的 `function`」。
- ⚠️ **走查器为什么按「最内层」取**：`app.js` 最外层是 `(function () { … })()` 那层 IIFE，它的函数体
  配平后就是**整个文件** —— 取「第一个匹配的函数体」会让「两个事实同处一个函数体」这条判据被模块
  包装器**恒真**满足（文件里出现过就等于同处一体）。这条教训由真语料上的 A/B 钉住。
- ⚠️ **射程**：**词法** —— 证「生产那句文案的函数以缺口为准、且到得了页面」，**不证**它被写进了哪个
  元素，也**不证**那一刻屏幕上的像素（后者归仓外 jsdom 探针按三态：有缺口 / 无缺口 / 零行）。一个
  「只把结果喂给零行态插槽」的改法仍会通过门禁（它至少不再以「列表空」为准）—— 这正是屏幕那一半
  必须由探针兜的原因（仓内 CI 无 JS 运行器，与本文档其余形状门禁同款）。
