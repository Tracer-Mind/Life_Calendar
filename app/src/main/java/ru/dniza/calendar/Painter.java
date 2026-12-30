package ru.dniza.calendar;

import android.content.res.AssetManager;
import android.graphics.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;

/** Platform drawing primitives for the display list defined in src/draw.rs. */
final class Painter {
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG);
    private final Paint pixel = new Paint();
    private final Typeface[] type = new Typeface[10];
    private final Path path = new Path();
    private final RectF r = new RectF();
    private final Rect visible = new Rect();
    private final Paint.Align[] align = { Paint.Align.LEFT, Paint.Align.CENTER, Paint.Align.RIGHT };
    private int[] colors;
    private Bitmap grid;

    Painter(AssetManager assets) {
        for (int i=4; i<=9; i++) {
            type[i] = new Typeface.Builder(assets, "Rubik.ttf")
                    .setFontVariationSettings("'wght' " + (i * 100)).build();
        }
        p.setStrokeCap(Paint.Cap.ROUND);
        p.setStrokeJoin(Paint.Join.ROUND);
    }

    private void readRect(ByteBuffer in) {
        float x = in.getFloat(), y = in.getFloat();
        r.set(x, y, x + in.getFloat(), y + in.getFloat());
    }

    // Round each gap to a physical pixel so the mosaic stays sharp on different densities.
    private void mosaic(Canvas canvas, ByteBuffer in, float scale) {
        readRect(in);
        float pitch = in.getFloat(), zoom = in.getFloat();
        float step = pitch * scale;
        int cols = in.getInt(), count = in.getInt();
        int w = Math.round(r.width()*scale), h = Math.round(r.height()*scale);
        if (count>0) {
            grid = null;
            colors = new int[count];
            in.asIntBuffer().get(colors);
            in.position(in.position() + 4*count);
        }
        if (colors==null || w<=0 || h<=0) return;
        if (zoom>1f) {
            // Only draw the cells intersecting the viewport. Never allocate a zoom-sized bitmap.
            if (!canvas.getClipBounds(visible)) return;
            int firstCol=Math.max(0,(int)((visible.left-r.left)/pitch));
            int firstRow=Math.max(0,(int)((visible.top-r.top)/pitch));
            int lastCol=Math.min(cols,1+(int)((visible.right-r.left)/pitch));
            int lastRow=Math.min((colors.length+cols-1)/cols,1+(int)((visible.bottom-r.top)/pitch));
            float inset=Math.max(0.5f/scale, pitch*0.09f);
            for (int row=firstRow;row<lastRow;row++) {
                float y=r.top+row*pitch;
                for (int col=firstCol;col<lastCol;col++) {
                    int i=row*cols+col;
                    if (i>=colors.length) break;
                    float x=r.left+col*pitch;
                    pixel.setColor(colors[i]);
                    canvas.drawRect(x+inset,y+inset,x+pitch-inset,y+pitch-inset,pixel);
                }
            }
            return;
        }
        if (count>0 || grid==null || grid.getWidth()!=w || grid.getHeight()!=h) {
            grid = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
            grid.setDensity(Bitmap.DENSITY_NONE);
            Canvas tiles = new Canvas(grid);
            int gap = Math.max(1, Math.round(step*0.19f));
            for (int i=0;i<colors.length;i++) {
                int x=i%cols, y=i/cols;
                int l=Math.round(x*step), t=Math.round(y*step);
                pixel.setColor(colors[i]);
                tiles.drawRect(l,t,Math.max(l+1,Math.round((x+1)*step)-gap),
                        Math.max(t+1,Math.round((y+1)*step)-gap),pixel);
            }
        }
        canvas.save();
        canvas.scale(1f/scale,1f/scale);
        canvas.drawBitmap(grid, Math.round(r.left*scale), Math.round(r.top*scale), null);
        canvas.restore();
    }

    void draw(Canvas canvas, byte[] data, float scale) {
        ByteBuffer in=ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
        in.get(); // host flags
        while (in.hasRemaining()) {
            int op=in.get();
            p.setStyle(Paint.Style.FILL);
            switch (op) {
                case 1:
                case 2: {
                    readRect(in);
                    float radius=in.getFloat();
                    if (op==2) {
                        p.setStyle(Paint.Style.STROKE);
                        p.setStrokeWidth(in.getFloat());
                    }
                    p.setColor(in.getInt());
                    canvas.drawRoundRect(r,radius,radius,p);
                    break;
                }
                case 4: {
                    float x=in.getFloat(), y=in.getFloat(), size=in.getFloat(), max=in.getFloat();
                    p.setColor(in.getInt());
                    int weight=in.get();
                    p.setTypeface(type[weight]);
                    p.setTextAlign(align[in.get()]);
                    int n=in.getShort() & 65535;
                    String text=new String(data,in.position(),n,StandardCharsets.UTF_8);
                    in.position(in.position()+n);
                    p.setLetterSpacing(weight>=7 ? -0.032f : -0.012f);
                    p.setTextSize(size);
                    float width=p.measureText(text);
                    if (width>max && max>0) p.setTextSize(size*max/width);
                    canvas.drawText(text,x,y-(p.ascent()+p.descent())*0.5f,p);
                    break;
                }
                case 5: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(in.getFloat());
                    p.setColor(in.getInt());
                    int n=in.get() & 255;
                    path.rewind();
                    path.moveTo(in.getFloat(),in.getFloat());
                    for (int i=1;i<n;i++) path.lineTo(in.getFloat(),in.getFloat());
                    canvas.drawPath(path,p);
                    break;
                }
                case 6:
                    readRect(in); canvas.save(); canvas.clipRect(r); break;
                case 7:
                    canvas.restore(); break;
                case 8:
                    mosaic(canvas,in,scale); break;
                case 10: {
                    float x=in.getFloat(), y=in.getFloat(), opacity=in.getFloat();
                    if (opacity<1) canvas.saveLayerAlpha(null,Math.round(opacity*255));
                    else canvas.save();
                    canvas.translate(x,y);
                    break;
                }
                default: throw new IllegalStateException("Unknown drawing op "+op);
            }
        }
    }
}
