package t.live;

import android.webkit.WebResourceResponse;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

/** The live view (Dolphin's LiveView.cpp, HTTP on 127.0.0.1) as an answer of the launcher's own origin. */
final class LiveStream {
    static WebResourceResponse open(int port, String id) throws IOException {
        final Socket s = new Socket();
        s.connect(new InetSocketAddress(InetAddress.getByAddress(new byte[] {127, 0, 0, 1}), port), 2000);
        s.getOutputStream().write(("GET /" + id + " HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
        final InputStream in = new BufferedInputStream(s.getInputStream(), 1 << 16);
        final StringBuilder head = new StringBuilder();
        while (head.indexOf("\r\n\r\n") < 0) {
            final int b = in.read();
            if (b < 0 || head.length() > 8192) { s.close(); throw new IOException("no view"); }
            head.append((char) b);
        }
        String type = "";
        for (String line : head.toString().split("\r\n")) if (line.toLowerCase().startsWith("content-type:")) type = line.substring(13).trim();
        final Map<String, String> headers = new HashMap<>();
        headers.put("Content-Type", type);
        headers.put("Cache-Control", "no-store");
        final InputStream body = new FilterInputStream(in) {
            @Override public void close() throws IOException { android.util.Log.i("LIVE", "stream closed by the page"); s.close(); }
        };
        return new WebResourceResponse("multipart/x-mixed-replace", null, 200, "OK", headers, body);
    }
}
