@echo off
rem Daily pulls, run by the Task Scheduler task "Honing Forecast daily pulls": the lobby monitor's uploads
rem (pnpm pull-lobby), then the analytics uploads (pnpm pull-analytics). Output appended to ignored\pull-daily.log.
cd /d "%~dp0.."
echo ==== %date% %time% >> ignored\pull-daily.log
call pnpm pull-lobby >> ignored\pull-daily.log 2>&1
call pnpm pull-analytics >> ignored\pull-daily.log 2>&1
