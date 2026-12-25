# kotlinx.serialization keeps generated serializers
-keepattributes *Annotation*, InnerClasses
-keepclassmembers class app.planner.data.** { *** Companion; kotlinx.serialization.KSerializer serializer(...); }
-keep,includedescriptorclasses class app.planner.data.**$$serializer { *; }
# WorkManager (pulled in by Glance widgets) builds its Room database by reflection; R8 stripped the constructor.
-keep class * extends androidx.room.RoomDatabase { <init>(); }
# R8 full mode keeps classes named by "-keep class X" but not their constructors. These are all created by reflection:
# WorkManager input mergers and workers (Glance renders widgets in a worker), and our widget tap callbacks.
-keep class * extends androidx.work.InputMerger { public <init>(); }
-keep class * extends androidx.work.ListenableWorker { public <init>(android.content.Context, androidx.work.WorkerParameters); }
-keep class * implements androidx.glance.appwidget.action.ActionCallback { <init>(); }
# Glance finds a widget's instances by its GlanceAppWidget/receiver class name. R8 class merging folded the four
# widget classes together, so refreshing one widget type re-rendered every widget with its content. Keep them distinct.
-keep class * extends androidx.glance.appwidget.GlanceAppWidget { *; }
-keep class * extends androidx.glance.appwidget.GlanceAppWidgetReceiver { *; }
