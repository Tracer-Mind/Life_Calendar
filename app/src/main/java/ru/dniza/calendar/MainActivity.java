package ru.dniza.calendar;

import android.animation.ValueAnimator;
import android.app.Activity;
import android.graphics.Canvas;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.*;
import java.time.LocalDate;

/** Android lifecycle, local clock, window insets and pointer forwarding. */
public final class MainActivity extends Activity {
    static { System.loadLibrary("lifedays"); }
    private static native long create(String directory, int epochDay, long now);
    private static native byte[] frame(long handle, float height, long now, boolean animations);
    private static native boolean event(long handle, int kind, float x, float y, long now);
    private static native void pinch(long handle, float x, float y, float span);
    private static native void updateDay(long handle, int epochDay);
    private static native void destroy(long handle);

    private long handle;
    private CalendarView calendar;
    private Object backCallback;
    private static int today() { return (int) LocalDate.now().toEpochDay(); }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
        }
        handle=create(getFilesDir().getAbsolutePath(),today(),SystemClock.uptimeMillis());
        calendar=new CalendarView();
        setContentView(calendar);
        if (Build.VERSION.SDK_INT >= 30) {
            calendar.setOnApplyWindowInsetsListener((v,insets)->{
                Insets b=insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                v.setPadding(b.left,b.top,b.right,b.bottom);
                return insets;
            });
            calendar.requestApplyInsets();
        }
    }
    private final Runnable tick = new Runnable() {
        public void run() {
            updateDay(handle,today());
            calendar.invalidate();
            calendar.postDelayed(this,60000-(System.currentTimeMillis()%60000));
        }
    };
    @Override public void onResume() {
        super.onResume();
        tick.run();
    }
    @Override public void onPause() {
        calendar.removeCallbacks(tick);
        super.onPause();
    }
    @Override public void onDestroy() {
        if (Build.VERSION.SDK_INT >= 33) configureBack(false);
        destroy(handle);
        handle=0;
        super.onDestroy();
    }
    @Override public void onBackPressed() {
        if (event(handle,4,0,0,SystemClock.uptimeMillis())) calendar.invalidate();
        else super.onBackPressed();
    }
    @android.annotation.TargetApi(33)
    private void configureBack(boolean enabled) {
        if (enabled && backCallback==null) {
            android.window.OnBackInvokedCallback cb=this::onBackPressed;
            backCallback=cb;
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT,cb);
        } else if (!enabled && backCallback!=null) {
            getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(
                    (android.window.OnBackInvokedCallback)backCallback);
            backCallback=null;
        }
    }

    private final class CalendarView extends View {
        final Painter painter=new Painter(getAssets());
        float scale=1, tx, ty;
        private boolean multi;
        CalendarView() {
            super(MainActivity.this);
            setBackgroundColor(0xfffffaf6);
            setClickable(true);
        }
        @Override protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            float w=getWidth()-getPaddingLeft()-getPaddingRight();
            float h=getHeight()-getPaddingTop()-getPaddingBottom();
            if (w<=0 || h<=0 || handle==0) return;
            scale=Math.min(w/390f,h/640f);
            float height=Math.min(910f,h/scale);
            tx=getPaddingLeft()+(w-390*scale)/2;
            ty=getPaddingTop()+(h-height*scale)/2;
            byte[] data=frame(handle,height,SystemClock.uptimeMillis(),ValueAnimator.areAnimatorsEnabled());
            canvas.save();
            canvas.translate(tx,ty);
            canvas.scale(scale,scale);
            canvas.clipRect(0,0,390,height);
            painter.draw(canvas,data,scale);
            canvas.restore();
            if ((data[0]&1)!=0) postInvalidateOnAnimation();
            else if ((data[0]&8)!=0) postInvalidateDelayed(40);
            if (Build.VERSION.SDK_INT>=33) configureBack((data[0]&2)!=0);
            if ((data[0]&4)!=0) performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK);
        }
        @Override public boolean onTouchEvent(MotionEvent e) {
            if (handle==0) return false;
            int action=e.getActionMasked();
            if (action==MotionEvent.ACTION_DOWN) multi=false;
            if (action==MotionEvent.ACTION_POINTER_DOWN) {
                multi=true;
                event(handle,MotionEvent.ACTION_CANCEL,0,0,e.getEventTime());
            }
            if (multi) {
                if (e.getPointerCount()==2 &&
                        (action==MotionEvent.ACTION_MOVE || action==MotionEvent.ACTION_POINTER_DOWN)) {
                    float x=e.getX(0), y=e.getY(0), x2=e.getX(1), y2=e.getY(1);
                    pinch(handle,((x+x2)*0.5f-tx)/scale,((y+y2)*0.5f-ty)/scale,
                            (float)Math.hypot(x2-x,y2-y)/scale);
                } else {
                    pinch(handle,0,0,0);
                }
                // A lifted finger after a pinch must not open a month.
                invalidate();
            } else if (action<=MotionEvent.ACTION_CANCEL) {
                if (action==MotionEvent.ACTION_MOVE) {
                    for (int i=0;i<e.getHistorySize();i++) {
                        event(handle,action,(e.getHistoricalX(i)-tx)/scale,
                                (e.getHistoricalY(i)-ty)/scale,e.getHistoricalEventTime(i));
                    }
                }
                event(handle,action,(e.getX()-tx)/scale,(e.getY()-ty)/scale,e.getEventTime());
                invalidate();
            }
            return true;
        }
    }
}
