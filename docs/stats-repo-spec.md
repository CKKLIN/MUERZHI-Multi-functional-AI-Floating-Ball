# 多应用使用统计仓库 — 分类与数据规范手册

> 适用仓库：
> - GitHub：`https://github.com/CKKLIN/Application-Usage-Statistics.git`（`owner: CKKLIN`, `repo: Application-Usage-Statistics`）
> - Gitee：`https://gitee.com/ckklin/application-usage-statistics.git`（`owner: ckklin`, `repo: application-usage-statistics`）

---

## 一、目录分类结构

所有应用共享同一个统计仓库，**严禁将不同应用的数据混放在同一目录**，统一按 `apps/<app_id>/` 进行隔离：

```text
.
├── README.md                              # 本规范手册
├── registry.json                          # 已接入应用清单（应用元数据索引）
└── apps/
    ├── muerzhi-aiball/                    # 应用 1：MUERZHI 万能 AI 悬浮球
    │   ├── summary.json                   # 应用级汇总统计（总设备数、总启动次数、版本分布等）
    │   └── devices/                       # 按设备唯一标识分片存储（避免单文件冲突与体积膨胀）
    │       ├── <device_id_1>.json
    │       └── <device_id_2>.json
    └── <other-app-id>/                    # 应用 2：后续接入的其他桌面/Web 应用
        ├── summary.json
        └── devices/
            └── <device_id>.json
```

### 命名约定
- **`app_id`**：全小写字母 + 数字 + 短横线（`^[a-z0-9-]+$`），例如 `muerzhi-aiball`。
- **`device_id`**：基于本机硬件标识或首次运行生成的稳定 UUID 做 SHA-256 截断（建议 16~32 位十六进制小写），同一台设备重装或升级后尽量保持一致或映射关联。
- **时间格式**：统一采用 **ISO 8601 带时区格式**（如 `2026-12-23T15:37:12+08:00`），便于跨时区排序与审计。

---

## 二、数据结构规范

### 1. 应用注册表 `registry.json`

```json
{
  "schemaVersion": "1.0.0",
  "updatedAt": "2026-12-23T15:37:12+08:00",
  "apps": [
    {
      "appId": "muerzhi-aiball",
      "appName": "MUERZHI 万能 AI 悬浮球",
      "platform": "windows-x64",
      "repoUrl": "https://github.com/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball",
      "createdAt": "2026-12-23T15:37:12+08:00"
    }
  ]
}
```

### 2. 单设备统计文件 `apps/<app_id>/devices/<device_id>.json`

每台设备一个独立 JSON 文件，避免多用户并发上报时修改同一个大文件导致 Git 写入冲突：

```json
{
  "schemaVersion": "1.0.0",
  "appId": "muerzhi-aiball",
  "appVersion": "2.4.3",
  "deviceId": "a1b2c3d4e5f60718",
  "installedAt": "2026-12-23T15:30:00+08:00",
  "lastSeenAt": "2026-12-23T15:37:12+08:00",
  "launchCount": 24,
  "recentLaunches": [
    "2026-12-23T15:37:12+08:00",
    "2026-12-23T14:10:05+08:00"
  ],
  "device": {
    "username": "Administrator",
    "computerName": "DESKTOP-XXXX",
    "manufacturer": "LENOVO",
    "model": "82XV",
    "os": "Windows 11",
    "arch": "x86_64"
  },
  "network": {
    "ip": "112.64.xxx.xxx",
    "country": "中国",
    "region": "上海市",
    "city": "上海市",
    "isp": "中国电信",
    "updatedAt": "2026-12-23T15:37:12+08:00"
  }
}
```

### 字段说明

| 字段 | 类型 | 说明 |
|---|---|---|
| `installedAt` | `string` | **首次安装/首次初始化时间**（仅首次写入时确定，后续版本升级不覆盖） |
| `lastSeenAt` | `string` | 最近一次启动并成功上报的时间 |
| `launchCount` | `number` | 累计启动次数 |
| `recentLaunches` | `string[]` | **最近 20 次启动时间**，按时间**倒序**排列（最新在 `[0]`），超过 20 条自动截断尾部 |
| `device.username` | `string` | 当前系统用户名（Windows `%USERNAME%`） |
| `device.computerName` | `string` | 计算机名称（`%COMPUTERNAME%`） |
| `device.manufacturer` | `string` | 电脑品牌/制造商（Windows 注册表/WMI `SystemManufacturer`） |
| `device.model` | `string` | 电脑具体型号（Windows 注册表/WMI `SystemProductName`） |
| `device.os` / `arch` | `string` | 操作系统与 CPU 架构 |
| `network.ip` | `string` | 上报时的公网出口 IP（建议由中转服务端从请求头提取） |
| `network.country/region/city/isp` | `string` | IP 解析出的归属地（国家 / 省份 / 城市 / 运营商） |

### 3. 应用汇总文件 `apps/<app_id>/summary.json`（可选定期聚合）

```json
{
  "appId": "muerzhi-aiball",
  "updatedAt": "2026-12-23T15:37:12+08:00",
  "totalDevices": 128,
  "totalLaunches": 1540,
  "versions": {
    "2.4.3": 96,
    "2.4.2": 32
  }
}
```

---

## 三、写入与同步规范

1. **安全架构（强烈推荐）**：
   - 客户端**禁止硬编码** GitHub / Gitee 写入 Token。
   - 推荐通过 **Cloudflare Workers / Vercel Serverless** 作为中转服务：
     1. 客户端启动后（在用户同意隐私/统计开关的前提下），向中转接口发送一次 `POST /collect`（附带 `appId`、`appVersion`、`deviceId`、`installedAt`、本地 `device` 信息与本次启动时间）。
     2. 中转服务端从 HTTP 请求中提取真实出口 `ip`，并自动调用 IP 归属地解析（如 Cloudflare `request.cf`、ip-api / ip.sb 等），补齐 `network` 字段。
     3. 服务端读取原 `apps/<app_id>/devices/<device_id>.json`（若存在则保留 `installedAt`，将新启动时间压入 `recentLaunches` 头部并截断至最多 20 条，递增 `launchCount`）。
     4. 服务端使用保存在环境变量中的 **GitHub Fine-grained Token** 与 **Gitee Token**，分别通过 Contents API 提交到 GitHub 与 Gitee 统计仓库（**双写或主写 GitHub + Actions 同步 Gitee**）。
2. **异步非阻塞**：
   - 客户端上报在后台异步执行（超时控制在 5 秒内），失败静默忽略，**绝不阻塞软件启动流程**。
3. **隐私合规开关**：
   - 由于采集包含系统用户名、电脑型号与公网 IP/归属地，应在软件设置界面提供明确的统计开关与说明。

---

## 四、Git 提交信息规范

每次写入统计仓库时统一提交格式，便于检索与回溯：

- 新增设备：`stats(<app_id>): register device <device_id>`
- 启动更新：`stats(<app_id>): ping <device_id> (<app_version>)`
- 汇总更新：`chore(<app_id>): update summary`
