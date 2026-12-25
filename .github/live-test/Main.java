package t.live;

import android.app.Activity;
import android.graphics.*;
import android.os.Bundle;
import android.util.Log;
import android.webkit.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;

public class Main extends Activity {
    static volatile boolean run = true;
    static void server(ServerSocket ss) {
        try {
            while (true) {
                final Socket s = ss.accept();
                new Thread(() -> {
                    int n = 0;
                    try {
                        final InputStream in = s.getInputStream();
                        int got = 0; while (got < 4) { int b = in.read(); if (b < 0) return; got = (b == '\r' || b == '\n') ? got + 1 : 0; }
                        final OutputStream out = s.getOutputStream();
                        out.write("HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=liveviewframe\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n".getBytes());
                        final Bitmap bm = Bitmap.createBitmap(854, 480, Bitmap.Config.ARGB_8888);
                        final int[] noise = new int[854 * 480];
                        final java.util.Random r = new java.util.Random(1);
                        while (run) {
                            final long t = System.nanoTime();
                            final int c = (n * 8) & 255;
                            for (int i = 0; i < noise.length; i += 7) noise[i] = 0xff000000 | r.nextInt(0x404040);
                            bm.setPixels(noise, 0, 854, 0, 0, 854, 480);
                            final Canvas cv = new Canvas(bm); final Paint p = new Paint(); p.setColor(Color.rgb(c, 255 - c, 0)); cv.drawRect(0, 0, 100, 100, p);
                            final ByteArrayOutputStream j = new ByteArrayOutputStream(); bm.compress(Bitmap.CompressFormat.JPEG, 80, j);
                            out.write(("--liveviewframe\r\nContent-Type: image/jpeg\r\nContent-Length: " + j.size() + "\r\n\r\n").getBytes());
                            j.writeTo(out); out.write("\r\n".getBytes()); out.flush(); n++;
                            Thread.sleep(Math.max(1, 33 - (System.nanoTime() - t) / 1000000));
                        }
                        Log.i("LIVE", "server ends the stream after " + n);
                    } catch (Exception e) { Log.i("LIVE", "server: watcher went after " + n + ": " + e); }
                    try { s.close(); } catch (IOException e) { }
                }).start();
            }
        } catch (IOException e) { Log.e("LIVE", "server", e); }
    }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        final ServerSocket ss;
        try { ss = new ServerSocket(0, 4, InetAddress.getByAddress(new byte[] {127, 0, 0, 1})); } catch (IOException e) { throw new RuntimeException(e); }
        new Thread(() -> server(ss)).start();
        final int port = ss.getLocalPort();
        final String html = "<body><script>const PORT=" + port + ";\n"
            + "const wait=ms=>new Promise(r=>setTimeout(r,ms));const c=document.createElement('canvas');c.width=c.height=1;const g=c.getContext('2d',{willReadFrequently:true});\n"
            + "async function look(name,src,cors){const i=new Image();if(cors)i.crossOrigin='anonymous';let loads=0,err=0;i.onload=()=>loads++;i.onerror=()=>err++;i.src=src;document.body.append(i);\n"
            + "const seen=new Set();let last='',changes=0,bad='';for(let k=0;k<250;k++){await wait(16);if(i.naturalWidth){try{g.drawImage(i,10,10,1,1,0,0,1,1);const d=g.getImageData(0,0,1,1).data;const v=d[0]+','+d[1];if(v!==last){changes++;last=v}seen.add(v)}catch(e){bad=String(e)}}}\n"
            + "console.log('RESULT '+name+' '+JSON.stringify({w:i.naturalWidth,loads,err,changes,seen:seen.size,bad}));return {i,errs:()=>err}}\n"
            + "(async()=>{console.log('RESULT ua '+navigator.userAgent);const a=await look('direct','http://127.0.0.1:'+PORT+'/x',true);a.i.src='';a.i.remove();await wait(500);\n"
            + "const b=await look('own','/live/'+PORT+'/x',false);b.i.src='';b.i.remove();await wait(1500);\n"
            + "const d=await look('own2','/live/'+PORT+'/y',false);T.stop();await wait(2500);console.log('RESULT after the end: errors '+d.errs()+' w '+d.i.naturalWidth);console.log('RESULT done')})()</script>";
        final WebView w = new WebView(this);
        w.getSettings().setJavaScriptEnabled(true);
        w.addJavascriptInterface(new Object() { @JavascriptInterface public void stop() { run = false; } }, "T");
        w.setWebChromeClient(new WebChromeClient() { @Override public boolean onConsoleMessage(ConsoleMessage m) { Log.i("LIVE", m.message()); return true; } });
        w.setWebViewClient(new WebViewClient() {
            @Override public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest q) {
                final String p = q.getUrl().getPath();
                if (!"launcher.emissary.android".equals(q.getUrl().getHost())) return null;
                if (p.startsWith("/live/")) {
                    try { final String[] a = p.split("/"); return LiveStream.open(Integer.parseInt(a[2]), a[3]); }
                    catch (IOException e) { Log.e("LIVE", "open", e); return new WebResourceResponse("text/plain", "utf-8", 404, "Not Found", null, null); }
                }
                return new WebResourceResponse("text/html", "utf-8", new ByteArrayInputStream(html.getBytes(StandardCharsets.UTF_8)));
            }
        });
        setContentView(w);
        w.loadUrl("https://launcher.emissary.android/index.html");
    }
}
