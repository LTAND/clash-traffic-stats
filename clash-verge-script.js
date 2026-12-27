// Define main function (script entry)

function main(config, profileName) {
  const directRules = [
    // ================= 隐私埋点与全局去广告 =================
    // 若个别正常链接被广告规则误杀，可在下面取消注释并添加域名放行：
    // 'DOMAIN-SUFFIX,example.com,DIRECT',
    'GEOSITE,category-ads-all,REJECT',              // 全局去广告与埋点拦截（注释此行可关闭）
    'DOMAIN,tracking.miui.com,REJECT',              // 小米电脑管家遥测埋点上报

    // ================= 国内常用域名直连 =================
    'DOMAIN-SUFFIX,deepseek.com,DIRECT',            // DeepSeek 官方服务与接口
    'DOMAIN-SUFFIX,steamcontent.com,DIRECT',        // Steam 游戏本体下载直连（不影响商店走代理）

    // ================= 聊天、会议与办公 =================
    'PROCESS-NAME,Weixin.exe,DIRECT',               // 微信 4.x 主程序
    'PROCESS-NAME,WeixinExt.exe,DIRECT',            // 微信 4.x 扩展进程
    'PROCESS-NAME,WeChatAppEx.exe,DIRECT',          // 微信小程序 / 内置浏览器（加上后微信内无法直接开外网）
    'PROCESS-NAME,WeChat.exe,DIRECT',               // 旧版微信 3.x（如仍使用）
    'PROCESS-NAME,QQ.exe,DIRECT',                   // QQ / QQNT
    'PROCESS-NAME,WXWork.exe,DIRECT',               // 企业微信
    'PROCESS-NAME,WXDrive.exe,DIRECT',              // 企业微信微盘同步
    'PROCESS-NAME,WeMailNode.exe,DIRECT',           // 企业微信邮件进程
    'PROCESS-NAME,DingTalk.exe,DIRECT',             // 钉钉
    'PROCESS-NAME,dingpan_sync.exe,DIRECT',         // 钉钉网盘同步
    'PROCESS-NAME,Feishu.exe,DIRECT',               // 飞书
    'PROCESS-NAME,video_conference_sdk.exe,DIRECT', // 飞书音视频会议独立进程（防开会走代理卡顿）
    'PROCESS-NAME,WeMeetApp.exe,DIRECT',            // 腾讯会议（避免走代理导致语音/视频卡顿）
    'PROCESS-NAME,Foxmail.exe,DIRECT',              // Foxmail 邮箱（若需收发 Gmail 可删掉此行）

    // ================= WPS 与国产 AI 办公 =================
    'PROCESS-NAME,wps.exe,DIRECT',                  // WPS 文字
    'PROCESS-NAME,et.exe,DIRECT',                   // WPS 表格
    'PROCESS-NAME,wpp.exe,DIRECT',                  // WPS 演示
    'PROCESS-NAME,wpspdf.exe,DIRECT',               // WPS PDF
    'PROCESS-NAME,wpsoffice.exe,DIRECT',            // WPS 主进程
    'PROCESS-NAME,wpscloudsvr.exe,DIRECT',          // WPS 云文档同步服务
    'PROCESS-NAME,promecefpluginhost.exe,DIRECT',   // WPS 内置网页插件进程
    'PROCESS-NAME,wpslingxi.exe,DIRECT',            // WPS 灵犀 AI
    'PROCESS-NAME,Doubao.exe,DIRECT',               // 豆包桌面端
    'PROCESS-NAME,Doubao_proxy.exe,DIRECT',         // 豆包后台代理组件
    'PROCESS-NAME,Doubao_browser_proxy.exe,DIRECT', // 豆包内置浏览器组件
    'PROCESS-NAME,ttdaemon.exe,DIRECT',             // 豆包后台守护进程
    'PROCESS-NAME,ima.copilot.exe,DIRECT',          // 腾讯 ima 知识库
    'PROCESS-NAME,Kimi.exe,DIRECT',                 // Kimi 桌面端
    'PROCESS-NAME,yuanbao.exe,DIRECT',              // 腾讯元宝桌面端
    'PROCESS-NAME,YoudaoNote.exe,DIRECT',           // 有道云笔记
    'PROCESS-NAME,Yuque.exe,DIRECT',                // 语雀桌面端
    'PROCESS-NAME,Wiz.exe,DIRECT',                  // 为知笔记
    'PROCESS-NAME,JianyingPro.exe,DIRECT',          // 剪映专业版
    'PROCESS-NAME,Pixso.exe,DIRECT',                // Pixso 协同设计
    'PROCESS-NAME,Qoder CN.exe,DIRECT',             // 阿里 Qoder 国内版

    // ================= 网盘与下载（最省代理流量） =================
    'PROCESS-NAME,aDrive.exe,DIRECT',               // 阿里云盘
    'PROCESS-NAME,QuarkCloudDrive.exe,DIRECT',      // 夸克网盘
    'PROCESS-NAME,BaiduNetdisk.exe,DIRECT',         // 百度网盘 UI
    'PROCESS-NAME,baidunetdiskhost.exe,DIRECT',     // 百度网盘真实传输核心（必加）
    'PROCESS-NAME,YunDetectService.exe,DIRECT',     // 百度网盘检测服务
    'PROCESS-NAME,Thunder.exe,DIRECT',              // 迅雷 UI
    'PROCESS-NAME,ThunderPlatform.exe,DIRECT',      // 迅雷平台核心
    'PROCESS-NAME,DownloadSDKServer.exe,DIRECT',    // 迅雷真实下载引擎（必加）
    'PROCESS-NAME,aria2c.exe,DIRECT',               // aria2 下载器（若常下 GitHub 资源建议删掉此行）
    'PROCESS-NAME,123pan.exe,DIRECT',               // 123 云盘
    'PROCESS-NAME,115Chrome.exe,DIRECT',            // 115 网盘
    'PROCESS-NAME,UCCloudDrive.exe,DIRECT',         // UC 网盘
    'PROCESS-NAME,eCloud.exe,DIRECT',               // 天翼云盘
    'PROCESS-NAME,qBittorrent.exe,DIRECT',          // qBittorrent（BT/PT 下载防封号）
    'PROCESS-NAME,BitComet.exe,DIRECT',             // 比特彗星（BT/PT 下载）
    'PROCESS-NAME,Motrix.exe,DIRECT',               // Motrix 下载器
    'PROCESS-NAME,uTorrent.exe,DIRECT',             // uTorrent（BT/PT 下载）

    // ================= 远程控制、局域网与系统安全工具 =================
    'PROCESS-NAME,AweSun.exe,DIRECT',               // 向日葵远程控制（新版主程序）
    'PROCESS-NAME,p2ptelemetry.exe,DIRECT',         // 向日葵 P2P 组件
    'PROCESS-NAME,SunloginClient.exe,DIRECT',       // 向日葵远程控制（旧版兼容）
    'PROCESS-NAME,ToDesk.exe,DIRECT',               // ToDesk 远程控制
    'PROCESS-NAME,ToDesk_Service.exe,DIRECT',       // ToDesk 后台服务
    'PROCESS-NAME,GameViewer.exe,DIRECT',           // 网易 UU 远程（GameViewer）
    'PROCESS-NAME,GameViewerService.exe,DIRECT',    // 网易 UU 远程后台服务
    'PROCESS-NAME,GameViewerServer.exe,DIRECT',     // 网易 UU 远程被控推流服务（必加）
    'PROCESS-NAME,GameViewerHealthd.exe,DIRECT',    // 网易 UU 远程守护进程
    'PROCESS-NAME,uuyc-mux.exe,DIRECT',             // 网易 UU 远程连接复用
    'PROCESS-NAME,localsend_app.exe,DIRECT',        // LocalSend 局域网互传
    'PROCESS-NAME,snapshake-desktop.exe,DIRECT',    // SnapShake 局域网互传
    'PROCESS-NAME,XiaomiPcManager.exe,DIRECT',      // 小米电脑管家
    'PROCESS-NAME,MiService.exe,DIRECT',            // 小米电脑服务
    'PROCESS-NAME,micont_service.exe,DIRECT',       // 小米互联互通服务
    'PROCESS-NAME,MAFSvr.exe,DIRECT',               // 小米管家埋点服务
    'PROCESS-NAME,LenovoPcManagerService.exe,DIRECT', // 联想电脑管家服务
    'PROCESS-NAME,LenovoAppupdate.exe,DIRECT',      // 联想应用更新
    'PROCESS-NAME,LISFService.exe,DIRECT',          // 联想互联网软件框架服务
    'PROCESS-NAME,LenovoInternetSoftwareFramework.exe,DIRECT', // 联想互联网软件框架
    'PROCESS-NAME,Appvant.exe,DIRECT',              // 联想电脑管家模块 (Appvant)
    'PROCESS-NAME,SLBAgent.exe,DIRECT',             // 联想电脑管家模块 (SLBAgent)
    'PROCESS-NAME,Lenovo.Modern.ImController.exe,DIRECT', // 联想系统接口基础服务
    'PROCESS-NAME,Lenovo.Modern.ImController.PluginHost.Device.exe,DIRECT', // 联想服务插件进程
    'PROCESS-NAME,HipsDaemon.exe,DIRECT',           // 火绒安全后台服务
    'PROCESS-NAME,HipsMain.exe,DIRECT',             // 火绒安全主界面
    'PROCESS-NAME,HipsTray.exe,DIRECT',             // 火绒安全托盘
    'PROCESS-NAME,HRUpdate.exe,DIRECT',             // 火绒安全更新
    'PROCESS-NAME,wsctrlsvc.exe,DIRECT',            // 火绒联网控制/升级服务
    'PROCESS-NAME,360Safe.exe,DIRECT',              // 360 安全卫士
    'PROCESS-NAME,360Tray.exe,DIRECT',              // 360 安全卫士托盘
    'PROCESS-NAME,QQPCTray.exe,DIRECT',             // 腾讯电脑管家托盘
    'PROCESS-NAME,HBuilderX.exe,DIRECT',            // HBuilderX

    // ================= 影音与音乐（防海外 IP 版权灰歌/锁区） =================
    'PROCESS-NAME,cloudmusic.exe,DIRECT',           // 网易云音乐
    'PROCESS-NAME,QQMusic.exe,DIRECT',              // QQ 音乐
    'PROCESS-NAME,KuGou.exe,DIRECT',                // 酷狗音乐
    'PROCESS-NAME,KwMusic.exe,DIRECT',              // 酷我音乐
    'PROCESS-NAME,SodaMusic.exe,DIRECT',            // 汽水音乐
    'PROCESS-NAME,lx-music-desktop.exe,DIRECT',     // 洛雪音乐
    'PROCESS-NAME,bodian_pc.exe,DIRECT',            // 波点音乐
    'PROCESS-NAME,QQLive.exe,DIRECT',               // 腾讯视频新版
    'PROCESS-NAME,QQLivePlayer.exe,DIRECT',         // 腾讯视频播放器
    'PROCESS-NAME,QQLiveService.exe,DIRECT',        // 腾讯视频后台下载服务
    'PROCESS-NAME,哔哩哔哩.exe,DIRECT',              // B 站桌面客户端
    'PROCESS-NAME,QyClient.exe,DIRECT',             // 爱奇艺
    'PROCESS-NAME,QyKernel.exe,DIRECT',             // 爱奇艺 P2P 核心
    'PROCESS-NAME,YoukuDesktop.exe,DIRECT',         // 优酷
    'PROCESS-NAME,douyin.exe,DIRECT',               // 抖音桌面版
    'PROCESS-NAME,MangoTV.exe,DIRECT',              // 芒果 TV
    'PROCESS-NAME,HuyaClient.exe,DIRECT',           // 虎牙直播
    'PROCESS-NAME,Douyu.exe,DIRECT',                // 斗鱼直播
    'PROCESS-NAME,YY.exe,DIRECT',                   // YY 语音
    'PROCESS-NAME,KOOK.exe,DIRECT',                 // KOOK 开黑啦

    // ================= 金融 / 电商 / 国内游戏平台 =================
    'PROCESS-NAME,hexin.exe,DIRECT',                // 同花顺
    'PROCESS-NAME,eastmoney.exe,DIRECT',            // 东方财富
    'PROCESS-NAME,AliWorkbench.exe,DIRECT',         // 千牛 / 阿里旺旺
    'PROCESS-NAME,5EClient.exe,DIRECT',             // 5E 对战平台
    'PROCESS-NAME,完美世界竞技平台.exe,DIRECT',      // 完美世界竞技平台
    'PROCESS-NAME,leigod.exe,DIRECT',               // 雷神加速器（避免与代理路由冲突）
    'PROCESS-NAME,leishenSdk.exe,DIRECT',           // 雷神加速器 SDK 子进程
    'PROCESS-NAME,uu.exe,DIRECT',                   // 网易 UU 加速器
    'PROCESS-NAME,wegame.exe,DIRECT',               // 腾讯 WeGame
    'PROCESS-NAME,TenioDL.exe,DIRECT',              // 腾讯游戏下载器
    'PROCESS-NAME,SGuard64.exe,DIRECT',             // 腾讯 ACE 反作弊
    'PROCESS-NAME,HYP.exe,DIRECT',                  // 米哈游启动器
    'PROCESS-NAME,FeverGames.exe,DIRECT',           // 网易发烧游戏
  ];

  // ================= 本地 geosite.dat 国内域名兜底 =================
  // 自动插入到原订阅 GEOIP,CN（或 MATCH）之前，保留订阅原有海外策略组且不重复添加
  const geoSiteDirectRules = [
    'GEOSITE,private,DIRECT',                       // 局域网 / 私有域名
    'GEOSITE,apple-cn,DIRECT',                      // 苹果国内 CDN
    'GEOSITE,microsoft@cn,DIRECT',                  // 微软国内 CDN
    'GEOSITE,category-games@cn,DIRECT',             // 国内游戏与 Steam 国区下载
    'GEOSITE,cn,DIRECT',                            // 完整中国大陆域名库（11 万+ 条）
  ];

  const baseRules = Array.isArray(config.rules) ? config.rules.slice() : [];
  const existingSet = new Set(baseRules.map((r) => String(r).trim().toLowerCase()));

  const topToAdd = [];
  for (const r of directRules) {
    const key = r.trim().toLowerCase();
    if (!existingSet.has(key)) {
      topToAdd.push(r);
      existingSet.add(key);
    }
  }

  const geoToAdd = [];
  for (const r of geoSiteDirectRules) {
    const key = r.trim().toLowerCase();
    if (!existingSet.has(key)) {
      geoToAdd.push(r);
      existingSet.add(key);
    }
  }

  let mergedBase = baseRules;
  if (geoToAdd.length > 0) {
    let insertIdx = baseRules.findIndex((r) => /^\s*GEOIP\s*,\s*CN\b/i.test(String(r)));
    if (insertIdx === -1) {
      insertIdx = baseRules.findIndex((r) => /^\s*MATCH\s*,/i.test(String(r)));
    }
    if (insertIdx === -1) {
      mergedBase = baseRules.concat(geoToAdd);
    } else {
      mergedBase = baseRules.slice(0, insertIdx).concat(geoToAdd, baseRules.slice(insertIdx));
    }
  }

  config.rules = topToAdd.concat(mergedBase);

  // ================= Hysteria2 自动切换 BBR 动态自适应带宽 =================
  // 删除机场虚标的固定 up/down（避免 Brutal 暴力发包丢包与运营商 UDP 限速），
  // 留空后 Mihomo 自动回退到 Google BBR，随任意宽带/热点动态适配速度。
  if (Array.isArray(config.proxies)) {
    for (const p of config.proxies) {
      if (p && String(p.type).toLowerCase() === 'hysteria2') {
        delete p.up;
        delete p.down;
      }
    }
  }

  return config;
}
