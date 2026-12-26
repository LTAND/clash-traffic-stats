// Define main function (script entry)

function main(config, profileName) {
  const directRules = [
    // ================= 隐私埋点拦截 =================
    'DOMAIN,tracking.miui.com,REJECT',              // 小米电脑管家遥测埋点上报

    // ================= 国内常用域名直连 =================
    'DOMAIN-SUFFIX,deepseek.com,DIRECT',            // DeepSeek 官方服务与接口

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
    'PROCESS-NAME,Lenovo.Modern.ImController.exe,DIRECT', // 联想系统接口基础服务
    'PROCESS-NAME,Lenovo.Modern.ImController.PluginHost.Device.exe,DIRECT', // 联想服务插件进程
    'PROCESS-NAME,HipsDaemon.exe,DIRECT',           // 火绒安全后台服务
    'PROCESS-NAME,HipsMain.exe,DIRECT',             // 火绒安全主界面
    'PROCESS-NAME,HipsTray.exe,DIRECT',             // 火绒安全托盘
    'PROCESS-NAME,wsctrlsvc.exe,DIRECT',            // 火绒联网控制/升级服务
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

    // ================= 国内游戏平台 / 加速器 =================
    'PROCESS-NAME,5EClient.exe,DIRECT',             // 5E 对战平台
    'PROCESS-NAME,完美世界竞技平台.exe,DIRECT',      // 完美世界竞技平台
    'PROCESS-NAME,leigod.exe,DIRECT',               // 雷神加速器（避免与代理路由冲突）
    'PROCESS-NAME,uu.exe,DIRECT',                   // 网易 UU 加速器
    'PROCESS-NAME,wegame.exe,DIRECT',               // 腾讯 WeGame
    'PROCESS-NAME,TenioDL.exe,DIRECT',              // 腾讯游戏下载器
    'PROCESS-NAME,SGuard64.exe,DIRECT',             // 腾讯 ACE 反作弊
    'PROCESS-NAME,HYP.exe,DIRECT',                  // 米哈游启动器
  ];

  if (!Array.isArray(config.rules)) {
    config.rules = [];
  }
  config.rules = directRules.concat(config.rules);

  return config;
}
